//! The person's own files that exist more than once, byte for byte.
//!
//! Works on the last scan: files of the same size are compared by a hash of their beginning, and only
//! those that still match are read whole. Only the person's kinds of files count (video, photos,
//! documents, music, archives, installers), and only where [`crate::pick`] lets them be picked:
//! programs keep equal files on purpose, and so do code projects. Nothing is chosen for the person, and [`recycle_copies`]
//! never lets the last copy go.

use crate::classify::{Kind, below_drive, classify};
use crate::clean::{Checks, Left, Outcome, Why, is_link, still_there};
use crate::history::Gone;
use crate::opened::Opened;
use crate::personal::Personal;
use crate::pick::{part_of, refusal};
use crate::scan::{FolderNode, Place};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::{File, FileTimes};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Smaller files are passed over: there are too many of them and they free next to nothing.
const MIN_BYTES: u64 = 1024 * 1024;
/// How much of the beginning is read first. Most files of the same size differ already here.
const HEAD: u64 = 64 * 1024;
/// How many files are read at once: enough for an SSD, not too many for a hard disk.
const READERS: usize = 4;
/// How many groups the window gets, those that would free the most.
const SHOWN: usize = 200;

/// One of several equal files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Twin {
    /// The full Windows path, `C:\Users\…`.
    pub path: String,
    /// Folder names from the scanned root down, and the file's own name.
    pub folders: Vec<String>,
    pub name: String,
    pub modified: Option<u64>,
    pub opened: Option<Opened>,
    /// The one of its group to keep, if the person asks the program to mark the rest.
    pub keep: bool,
    /// In a personal folder, so it goes only alone, after a look; set by [`note_personal`].
    pub personal: bool,
}

/// Files with the same contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Twins {
    /// The size of each.
    pub bytes: u64,
    pub files: Vec<Twin>,
}

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    /// What would be freed if one file of each group stayed, those not shown included.
    pub spare_bytes: u64,
    /// The groups that free the most, biggest first.
    pub groups: Vec<Twins>,
    /// How many smaller groups are not shown.
    pub hidden_groups: u64,
}

/// Notes which files lie in the person's own folders.
pub fn note_personal(groups: &mut [Twins], personal: &Personal) {
    for file in groups.iter_mut().flat_map(|g| &mut g.files) {
        file.personal = personal.theme_of(&file.path, false).is_some();
    }
}

/// How far a running search has got, and the way to stop it.
#[derive(Debug, Default)]
pub struct Search {
    done: AtomicU64,
    total: AtomicU64,
    stopped: AtomicBool,
}

impl Search {
    /// Bytes compared and bytes to compare.
    pub fn progress(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }
}

/// The person's own files of `tree` that share their size with another, by that size. Taken apart from
/// [`find`], so the tree need not be held while the files are read.
pub struct SameSize(Vec<(u64, Vec<Twin>)>);

impl SameSize {
    /// `base` says where the tree lies.
    pub fn of(tree: &FolderNode, base: &Place) -> SameSize {
        let mut by_size = HashMap::new();
        collect(tree, base, &mut Vec::new(), &mut by_size);
        let own = by_size
            .into_iter()
            .filter_map(|(bytes, mut files): (u64, Vec<Twin>)| {
                if files.len() > 1 {
                    files.retain(|file| is_own(file, base));
                }
                (files.len() > 1).then_some((bytes, files))
            })
            .collect();
        SameSize(own)
    }
}

/// Finds which of the files are equal. `None` when stopped.
pub fn find(files: SameSize, search: &Search) -> Option<Found> {
    find_at(files, search, &|path| PathBuf::from(path))
}

/// [`find`], with `real` turning a Windows path into its place on this disk, for tests.
fn find_at(
    files: SameSize,
    search: &Search,
    real: &(dyn Fn(&str) -> PathBuf + Sync),
) -> Option<Found> {
    let SameSize(mut same_size) = files;
    let total = same_size.iter().map(|(b, f)| b * f.len() as u64).sum();
    search.total.store(total, Ordering::Relaxed);
    // The biggest first, so the long reads do not all come at the end.
    same_size.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));

    let compare = || {
        same_size
            .into_par_iter()
            .flat_map_iter(|(bytes, files)| equal_ones(bytes, files, search, real))
            .collect::<Vec<Twins>>()
    };
    let mut groups = match rayon::ThreadPoolBuilder::new().num_threads(READERS).build() {
        Ok(pool) => pool.install(compare),
        Err(_) => compare(),
    };
    if search.is_stopped() {
        return None;
    }
    let spare = |g: &Twins| g.bytes * (g.files.len() as u64 - 1);
    groups.sort_by(|a, b| {
        spare(b)
            .cmp(&spare(a))
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
    let spare_bytes = groups.iter().map(spare).sum();
    let hidden_groups = groups.len().saturating_sub(SHOWN) as u64;
    groups.truncate(SHOWN);
    Some(Found {
        spare_bytes,
        groups,
        hidden_groups,
    })
}

/// Every file big enough and wholly on this disk, by size: reading one that is in the cloud would
/// download it. Programs and code projects are left out: they look for their files where they put
/// them, equal or not.
fn collect(
    folder: &FolderNode,
    base: &Place,
    folders: &mut Vec<String>,
    by_size: &mut HashMap<u64, Vec<Twin>>,
) {
    for file in &folder.files {
        if file.bytes >= MIN_BYTES && file.in_cloud == 0 {
            let path = base.full_path(folders, &file.name);
            by_size.entry(file.bytes).or_default().push(Twin {
                opened: base.history.for_file(&path, file.accessed),
                path,
                folders: folders.clone(),
                name: file.name.clone(),
                modified: file.modified,
                keep: false,
                personal: false,
            });
        }
    }
    for sub in &folder.folders {
        let path = base.full_path(folders, &sub.name);
        let class = classify(&below_drive(&path), true);
        if part_of(None, Some(sub), &path, class, base).is_none() {
            folders.push(sub.name.clone());
            collect(sub, base, folders, by_size);
            folders.pop();
        }
    }
}

/// Whether it is a file of the person's own kind that may be picked at all.
fn is_own(twin: &Twin, base: &Place) -> bool {
    let mut path: Vec<String> = base.below.iter().chain(&twin.folders).cloned().collect();
    path.push(twin.name.clone());
    let class = classify(&path, false);
    let own = matches!(
        class.kind,
        Kind::Video
            | Kind::Music
            | Kind::Pictures
            | Kind::Documents
            | Kind::Archives
            | Kind::Installers
            | Kind::Personal
    );
    own && refusal(base, &path, class, None).is_none()
}

/// The groups of equal files among `files`, all of `bytes` size.
fn equal_ones(
    bytes: u64,
    files: Vec<Twin>,
    search: &Search,
    real: &(dyn Fn(&str) -> PathBuf + Sync),
) -> Vec<Twins> {
    let compared = |bytes: u64| {
        search.done.fetch_add(bytes, Ordering::Relaxed);
    };
    let count = files.len() as u64;
    let alike = same_by(files, |twin| {
        hash(&real(&twin.path), HEAD, search, &mut |_| ()).map(|(hash, _)| hash)
    });
    let left: usize = alike.iter().map(Vec::len).sum();
    compared((count - left as u64) * bytes);
    let mut found = Vec::new();
    for alike in alike {
        let equal = same_by(alike, |twin| {
            let mut read = 0;
            let whole = hash(&real(&twin.path), bytes, search, &mut |count| {
                read += count;
                compared(count);
            });
            compared(bytes - read); // what could not be read
            // Shorter than the scan saw: it has changed.
            whole
                .filter(|(_, size)| *size == bytes)
                .map(|(hash, _)| hash)
        });
        for mut equal in equal {
            drop_other_names(&mut equal, real);
            if equal.len() < 2 {
                continue;
            }
            equal.sort_by(|a, b| a.path.cmp(&b.path));
            if let Some(best) = (0..equal.len()).min_by_key(|&i| worth_keeping(&equal[i])) {
                equal[best].keep = true;
            }
            found.push(Twins {
                bytes,
                files: equal,
            });
        }
    }
    found
}

/// Parts `files` by `key`, leaving out what could not be read and what has no pair.
fn same_by(files: Vec<Twin>, key: impl Fn(&Twin) -> Option<blake3::Hash>) -> Vec<Vec<Twin>> {
    let mut groups: HashMap<blake3::Hash, Vec<Twin>> = HashMap::new();
    for twin in files {
        if let Some(hash) = key(&twin) {
            groups.entry(hash).or_default().push(twin);
        }
    }
    groups.into_values().filter(|g| g.len() > 1).collect()
}

/// The hash of up to `limit` bytes from the beginning, and how many there were. `None` when it can't
/// be read, is a link or a cloud file by now, or the search was stopped. Tells `heard` of each piece
/// read.
fn hash(
    path: &Path,
    limit: u64,
    search: &Search,
    heard: &mut dyn FnMut(u64),
) -> Option<(blake3::Hash, u64)> {
    if search.is_stopped() || is_link(&std::fs::symlink_metadata(path).ok()?) {
        return None;
    }
    let file = Quiet::open(path).ok()?;
    let mut file = (&file.0).take(limit);
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![
        0u8;
        if limit > HEAD {
            1024 * 1024
        } else {
            HEAD as usize
        }
    ];
    let mut size = 0;
    loop {
        if search.is_stopped() {
            return None;
        }
        let count = file.read(&mut buffer).ok()?;
        if count == 0 {
            return Some((hasher.finalize(), size));
        }
        hasher.update(&buffer[..count]);
        size += count as u64;
        heard(count as u64);
    }
}

/// A file open to read so that this does not count as the person opening it: "last opened" must stay
/// true. Asking Windows not to note the reading is not enough on every drive, so the time it had is also
/// put back at the end.
struct Quiet(File, Option<FileTimes>);

impl Quiet {
    fn open(path: &Path) -> io::Result<Quiet> {
        // Read before the file is opened: opening may count too.
        let opened = std::fs::metadata(path).and_then(|meta| meta.accessed());
        let times = opened.ok().map(|at| FileTimes::new().set_accessed(at));
        Ok(Quiet(open_quietly(path)?, times))
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        if let Some(times) = self.1 {
            // Fails only where the file could be opened just to read; its times do not change there.
            let _ = self.0.set_times(times);
        }
    }
}

/// Opens a file and asks Windows not to note its reading.
#[cfg(windows)]
#[allow(unsafe_code)]
fn open_quietly(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{FILETIME, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        FILE_GENERIC_READ, FILE_WRITE_ATTRIBUTES, SetFileTime,
    };
    let opened = File::options()
        .access_mode((FILE_GENERIC_READ | FILE_WRITE_ATTRIBUTES).0)
        .open(path);
    let Ok(file) = opened else {
        return File::open(path); // a read-only place: its times do not change anyway
    };
    // All ones: reads through this handle leave the time of last access as it is.
    let keep = FILETIME {
        dwLowDateTime: u32::MAX,
        dwHighDateTime: u32::MAX,
    };
    // SAFETY: the handle is open for the whole call; the other two times are not given.
    let _ = unsafe { SetFileTime(HANDLE(file.as_raw_handle()), None, Some(&keep), None) };
    Ok(file)
}

#[cfg(not(windows))]
fn open_quietly(path: &Path) -> io::Result<File> {
    File::open(path)
}

/// Leaves one name of each real file: several names (hard links) of one file take its space once.
fn drop_other_names(twins: &mut Vec<Twin>, real: &(dyn Fn(&str) -> PathBuf + Sync)) {
    let mut seen = HashSet::new();
    twins.retain(|twin| {
        same_file::Handle::from_path(real(&twin.path)).is_ok_and(|handle| seen.insert(handle))
    });
}

/// Orders the files of a group: the least is the one to keep. A file put in its place beats one left
/// in Downloads or on the desktop, then the older one, then the shorter path.
fn worth_keeping(twin: &Twin) -> (bool, u64, usize) {
    let passing = twin
        .folders
        .iter()
        .any(|f| f.eq_ignore_ascii_case("Downloads") || f.eq_ignore_ascii_case("Desktop"));
    (passing, twin.modified.unwrap_or(u64::MAX), twin.path.len())
}

/// Sends the files of `groups` named in `chosen` (full paths) to the Recycle Bin through `send`, each
/// checked again first. In every group a file that was not chosen must still be there unchanged since
/// `scanned_at`, or nothing of that group goes. A personal one stays. Paths that are not in `groups` are ignored.
pub fn recycle_copies(
    groups: &[Twins],
    chosen: &HashSet<String>,
    scanned_at: u64,
    checks: &Checks,
    send: impl FnMut(&Path) -> Result<(), Why>,
    go_on: impl FnMut(usize) -> bool,
) -> Outcome {
    let place = |path: &str| PathBuf::from(path);
    recycle_at(groups, chosen, scanned_at, checks, &place, send, go_on)
}

/// [`recycle_copies`], with `place` turning a Windows path into its place on this disk, for tests.
fn recycle_at(
    groups: &[Twins],
    chosen: &HashSet<String>,
    scanned_at: u64,
    checks: &Checks,
    place: &dyn Fn(&str) -> PathBuf,
    mut send: impl FnMut(&Path) -> Result<(), Why>,
    mut go_on: impl FnMut(usize) -> bool,
) -> Outcome {
    let unchanged = |twin: &Twin| match still_there(&twin.path, false, checks, place) {
        Ok(newest) if newest <= scanned_at => Ok(()),
        Ok(_) => Err(Why::Changed),
        Err(why) => Err(why),
    };
    let mut outcome = Outcome::default();
    let mut done = 0;
    for group in groups {
        let (going, staying): (Vec<&Twin>, Vec<&Twin>) =
            group.files.iter().partition(|f| chosen.contains(&f.path));
        for twin in going {
            if outcome.not_reached > 0 || !go_on(done) {
                outcome.not_reached += 1;
                continue;
            }
            done += 1;
            // Asked before each one: the copy that stays must be there at that very moment.
            let safe = if twin.personal {
                Err(Why::Personal)
            } else if staying.iter().any(|kept| unchanged(kept).is_ok()) {
                unchanged(twin)
            } else {
                Err(Why::LastCopy)
            };
            match safe.and_then(|()| send(&place(&twin.path))) {
                Ok(()) => {
                    outcome.recycled += 1;
                    outcome.recycled_bytes += group.bytes;
                    outcome.gone.push(Gone {
                        path: twin.path.clone(),
                        bytes: group.bytes,
                    });
                }
                Err(why) => outcome.left.push(Left {
                    path: twin.path.clone(),
                    group: None,
                    bytes: group.bytes,
                    why,
                }),
            }
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::{ScanProgress, scan};

    const MB: usize = 1024 * 1024;

    /// A disk `D:` under a temporary folder.
    struct Fake(tempfile::TempDir);

    impl Fake {
        fn new() -> Self {
            Fake(tempfile::tempdir().expect("temp dir"))
        }

        fn real(&self, windows: &str) -> PathBuf {
            below_drive(windows)
                .iter()
                .fold(self.0.path().to_path_buf(), |path, part| path.join(part))
        }

        fn make(&self, windows: &str, contents: &[u8]) {
            let real = self.real(windows);
            std::fs::create_dir_all(real.parent().expect("parent")).expect("mkdir");
            std::fs::write(real, contents).expect("write");
        }

        fn find(&self, search: &Search) -> Option<Found> {
            let tree = scan(self.0.path(), &ScanProgress::default()).expect("scans");
            let history = History::default();
            let base = Place {
                drive: "D:",
                below: &[],
                history: &history,
                profile: Some(r"C:\Users\a"),
                in_use: &InUse::default(),
                around: None,
            };
            find_at(SameSize::of(&tree, &base), search, &|path| self.real(path))
        }

        fn recycle(&self, groups: &[Twins], chosen: &[&str], scanned_at: u64) -> Outcome {
            let checks = Checks {
                on_fixed_drive: &|_| true,
                profile: Some(r"C:\Users\a"),
            };
            recycle_at(
                groups,
                &chosen.iter().map(|&path| path.to_owned()).collect(),
                scanned_at,
                &checks,
                &|path| self.real(path),
                |path| std::fs::remove_file(path).map_err(|_| Why::Busy),
                |_| true,
            )
        }
    }

    fn bytes_with(size: usize, at: usize, value: u8) -> Vec<u8> {
        let mut contents = vec![7u8; size];
        contents[at] = value;
        contents
    }

    fn paths(group: &Twins) -> Vec<&str> {
        group.files.iter().map(|f| f.path.as_str()).collect()
    }

    fn later() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs()
            + 60
    }

    #[test]
    fn finds_only_files_equal_to_the_last_byte() {
        let fake = Fake::new();
        let film = bytes_with(2 * MB, 0, 1);
        fake.make(r"D:\Films\a.mp4", &film);
        fake.make(r"D:\Downloads\a (1).mp4", &film);
        // The same size, but another beginning or another end.
        fake.make(r"D:\Films\head.mp4", &bytes_with(2 * MB, 5, 9));
        let mut end = film.clone();
        end[2 * MB - 1] = 9;
        fake.make(r"D:\Films\end.mp4", &end);
        // Equal, but small, a program's, unknown, or behind a wall.
        for name in ["small.mp4", "small2.mp4"] {
            fake.make(&format!(r"D:\Films\{name}"), b"x");
        }
        for folder in [r"D:\Program Files\A", r"D:\Tools\B"] {
            fake.make(&format!(r"{folder}\x.exe"), &vec![1; MB]);
            fake.make(&format!(r"{folder}\x.dat"), &vec![1; MB]);
        }

        let search = Search::default();
        let found = fake.find(&search).expect("not stopped");
        assert_eq!(found.groups.len(), 1);
        let group = &found.groups[0];
        assert_eq!(paths(group), [r"D:\Downloads\a (1).mp4", r"D:\Films\a.mp4"]);
        assert_eq!(
            group.files.iter().map(|f| f.keep).collect::<Vec<_>>(),
            [false, true]
        );
        assert_eq!((found.spare_bytes, found.hidden_groups), (2 * MB as u64, 0));
        let (done, total) = search.progress();
        assert_eq!((done, total), (8 * MB as u64, 8 * MB as u64));
    }

    #[test]
    fn programs_and_code_projects_keep_their_files() {
        let fake = Fake::new();
        let film = vec![1; MB];
        // A clone has a `.git` folder, a second working copy of it a `.git` file.
        fake.make(r"D:\studio\.git\HEAD", b"x");
        fake.make(r"D:\studio-2\.git", b"x");
        fake.make(r"D:\studio\data\clip\source.mp4", &film);
        fake.make(r"D:\studio-2\data\source.mp4", &film);
        fake.make(r"D:\Player\player.exe", b"x");
        fake.make(r"D:\Player\codec.dll", b"x");
        fake.make(r"D:\Player\media\intro.mp4", &film);
        fake.make(r"D:\Films\a.mp4", &film);
        let found = fake.find(&Search::default()).expect("not stopped");
        assert!(found.groups.is_empty(), "{found:?}");

        fake.make(r"D:\Films\b.mp4", &film);
        let found = fake.find(&Search::default()).expect("not stopped");
        assert_eq!(
            paths(&found.groups[0]),
            [r"D:\Films\a.mp4", r"D:\Films\b.mp4"]
        );
    }

    #[test]
    fn several_names_of_one_file_are_not_copies() {
        let fake = Fake::new();
        fake.make(r"D:\a.mp4", &vec![1; MB]);
        std::fs::hard_link(fake.real(r"D:\a.mp4"), fake.real(r"D:\b.mp4")).expect("hard link");
        let found = fake.find(&Search::default()).expect("not stopped");
        assert!(found.groups.is_empty(), "{found:?}");
    }

    #[test]
    fn stops_when_asked() {
        let fake = Fake::new();
        fake.make(r"D:\a.mp4", &vec![1; MB]);
        fake.make(r"D:\b.mp4", &vec![1; MB]);
        let search = Search::default();
        search.stop();
        assert_eq!(fake.find(&search), None);
    }

    #[test]
    fn the_last_copy_never_goes() {
        let fake = Fake::new();
        for name in ["a", "b", "c"] {
            fake.make(&format!(r"D:\{name}.mp4"), &vec![1; MB]);
        }
        let groups = fake.find(&Search::default()).expect("not stopped").groups;
        let (a, b, c) = (r"D:\a.mp4", r"D:\b.mp4", r"D:\c.mp4");

        // All chosen: nothing would stay.
        let outcome = fake.recycle(&groups, &[a, b, c], later());
        assert_eq!(outcome.recycled, 0);
        assert!(outcome.left.iter().all(|l| l.why == Why::LastCopy));

        // One stays, so the others may go; a path the search never found is ignored.
        let outcome = fake.recycle(&groups, &[a, r"D:\other.mp4"], later());
        assert_eq!((outcome.recycled, outcome.left.len()), (1, 0));
        assert_eq!(outcome.gone[0].path, a);

        // `c` stays by choice but is gone from the disk: then `b` is the last one.
        std::fs::remove_file(fake.real(c)).expect("removes");
        let outcome = fake.recycle(&groups, &[b], later());
        assert_eq!(outcome.left[0].why, Why::LastCopy);
        assert!(fake.real(b).exists());
    }

    #[test]
    fn reading_does_not_count_as_opening() {
        let fake = Fake::new();
        let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        let names = [r"D:\a.mp4", r"D:\b.mp4"];
        for name in names {
            fake.make(name, &vec![1; MB]);
            let file = File::options().write(true).open(fake.real(name));
            let times = FileTimes::new().set_accessed(long_ago);
            file.expect("opens").set_times(times).expect("sets");
        }
        let found = fake.find(&Search::default()).expect("not stopped");
        assert_eq!(found.groups.len(), 1);
        for name in names {
            let meta = std::fs::metadata(fake.real(name)).expect("is there");
            assert_eq!(meta.accessed().expect("known"), long_ago, "{name}");
        }
    }

    #[test]
    fn a_personal_copy_stays() {
        let fake = Fake::new();
        let (a, b) = (r"D:\a.mp4", r"D:\b.mp4");
        fake.make(a, &vec![1; MB]);
        fake.make(b, &vec![1; MB]);
        let mut groups = fake.find(&Search::default()).expect("not stopped").groups;
        for file in groups[0].files.iter_mut().filter(|f| f.path == a) {
            file.personal = true;
        }
        let outcome = fake.recycle(&groups, &[a], later());
        assert_eq!((outcome.recycled, outcome.left[0].why), (0, Why::Personal));
        assert_eq!(fake.recycle(&groups, &[b], later()).recycled, 1);
    }

    #[test]
    fn a_file_changed_since_the_scan_stays() {
        let fake = Fake::new();
        fake.make(r"D:\a.mp4", &vec![1; MB]);
        fake.make(r"D:\b.mp4", &vec![1; MB]);
        let groups = fake.find(&Search::default()).expect("not stopped").groups;
        let outcome = fake.recycle(&groups, &[r"D:\a.mp4"], later() - 3_600);
        assert_eq!((outcome.recycled, outcome.left.len()), (0, 1));
    }
}
