//! Cleaning: what can go, and sending it to the Recycle Bin. Never anything else.
//!
//! A plan is built from the last scan's tree and the rules of [`crate::classify`]: temporary files,
//! caches, and (only when the person picks them) old installers in Downloads. The window shows the
//! plan and asks; only then [`recycle`] runs, and it checks every path again first: it must still
//! exist, not be a link or junction, still be in the same group, not be a protected place, lie on a
//! fixed drive, and for temporary files still be older than a week. What passes goes to the Recycle
//! Bin, so all of it can be put back.

use crate::classify::{Class, Kind, Safety, below_drive, classify};
use crate::scan::{FileNode, FolderNode};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A group on the "can be cleaned" screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    /// Temporary files and crash reports, older than a week.
    Temp,
    /// Browser caches and the like, which programs make again.
    Caches,
    /// Installers in Downloads: only the person knows whether they are still wanted.
    Installers,
}

/// Temporary files younger than this are left alone: an installer may still need them after a restart.
const TEMP_MIN_AGE: u64 = 7 * 24 * 60 * 60;

impl Group {
    /// The group a thing belongs to, if it can be cleaned at all.
    fn of(class: Class) -> Option<Group> {
        match (class.safety, class.kind) {
            (Safety::Safe, Kind::Temp) => Some(Group::Temp),
            (Safety::Safe, Kind::Cache) => Some(Group::Caches),
            (Safety::Review, Kind::Installers) => Some(Group::Installers),
            _ => None,
        }
    }

    /// Whether the screen ticks the group by itself; the person always confirms.
    pub fn on_by_default(self) -> bool {
        self != Group::Installers
    }

    fn min_age(self) -> u64 {
        match self {
            Group::Temp => TEMP_MIN_AGE,
            Group::Caches | Group::Installers => 0,
        }
    }
}

/// One thing the plan offers to clean: a file or a whole folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    /// Its number in the plan; the window sends these back.
    pub id: usize,
    pub group: Group,
    /// The full Windows path, `C:\Users\…`.
    pub path: String,
    pub is_folder: bool,
    pub bytes: u64,
    /// The newest change inside it (for a file, its own), seconds since 1970.
    pub newest: Option<u64>,
}

/// A group as the screen shows it: its words, its total, every id in it and its biggest items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupView {
    pub group: Group,
    pub title: &'static str,
    pub what: &'static str,
    pub on_by_default: bool,
    pub bytes: u64,
    /// Every candidate of the group, so ticking the group takes all of them.
    pub ids: Vec<usize>,
    /// The biggest ones, for the list on screen.
    pub items: Vec<Candidate>,
}

impl Group {
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Group::Temp => (
                "Тимчасові файли",
                "Тимчасові файли Windows і програм, старші за тиждень, і звіти про збої. Свіжіші лишаються: їх ще може чекати інсталятор.",
            ),
            Group::Caches => (
                "Кеші",
                "Кеші браузерів і Python. Програми створять їх знову, перші сторінки відкриються трохи повільніше.",
            ),
            Group::Installers => (
                "Інсталятори в Завантаженнях",
                "Якщо програму вже встановлено, її інсталятор можна прибрати. Познач лише ті, що точно не потрібні.",
            ),
        }
    }
}

/// The plan grouped for the screen, groups in a fixed order, each with up to `shown` biggest items.
pub fn summarize(plan: &[Candidate], shown: usize) -> Vec<GroupView> {
    [Group::Temp, Group::Caches, Group::Installers]
        .into_iter()
        .filter_map(|group| {
            let mut members: Vec<&Candidate> = plan.iter().filter(|c| c.group == group).collect();
            if members.is_empty() {
                return None;
            }
            members.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
            let (title, what) = group.words();
            Some(GroupView {
                group,
                title,
                what,
                on_by_default: group.on_by_default(),
                bytes: members.iter().map(|c| c.bytes).sum(),
                ids: members.iter().map(|c| c.id).collect(),
                items: members.iter().take(shown).map(|c| (*c).clone()).collect(),
            })
        })
        .collect()
}

/// What can be cleaned under `tree`, a scan of the folder at `drive` + `below` (`C:` and the folder
/// names below it). `now` is in seconds since 1970.
pub fn plan(tree: &FolderNode, drive: &str, below: &[String], now: u64) -> Vec<Candidate> {
    let mut found = Vec::new();
    let mut path = below.to_vec();
    walk(tree, drive, &mut path, now, &mut found);
    for (id, candidate) in found.iter_mut().enumerate() {
        candidate.id = id;
    }
    found
}

fn walk(
    folder: &FolderNode,
    drive: &str,
    path: &mut Vec<String>,
    now: u64,
    found: &mut Vec<Candidate>,
) {
    // Files are judged only where the folder can hold something to clean: in temporary and cache
    // places and in personal folders such as Downloads. Elsewhere (Windows, programs) never.
    let here = classify(path, true);
    let files_matter = matches!(here.kind, Kind::Temp | Kind::Cache | Kind::Personal);
    if files_matter && !path.is_empty() {
        for file in &folder.files {
            path.push(file.name.clone());
            if let Some(group) = Group::of(classify(path, false))
                && old_enough(group, file.modified, now)
                && file.bytes > 0
            {
                found.push(candidate(
                    drive,
                    path,
                    group,
                    false,
                    file.bytes,
                    file.modified,
                ));
            }
            path.pop();
        }
    }
    for sub in &folder.folders {
        path.push(sub.name.clone());
        let group = Group::of(classify(path, true));
        match group {
            Some(group) if !sub.unreadable && sub.bytes > 0 => {
                let newest = newest_change(sub);
                if old_enough(group, newest, now) {
                    found.push(candidate(drive, path, group, true, sub.bytes, newest));
                } else {
                    // Too fresh as a whole: what is old inside can still go.
                    walk(sub, drive, path, now, found);
                }
            }
            _ => walk(sub, drive, path, now, found),
        }
        path.pop();
    }
}

fn candidate(
    drive: &str,
    path: &[String],
    group: Group,
    is_folder: bool,
    bytes: u64,
    newest: Option<u64>,
) -> Candidate {
    Candidate {
        id: 0,
        group,
        path: full_path(drive, path),
        is_folder,
        bytes,
        newest,
    }
}

fn full_path(drive: &str, path: &[String]) -> String {
    let mut full = drive.to_owned();
    for part in path {
        full.push('\\');
        full.push_str(part);
    }
    full
}

/// Old enough for its group. A temporary item whose age is unknown is left alone.
fn old_enough(group: Group, newest: Option<u64>, now: u64) -> bool {
    match group.min_age() {
        0 => true,
        age => newest.is_some_and(|at| now.saturating_sub(at) >= age),
    }
}

/// The newest change of any file under `folder`.
fn newest_change(folder: &FolderNode) -> Option<u64> {
    let files = folder.files.iter().filter_map(|f: &FileNode| f.modified);
    let deeper = folder.folders.iter().filter_map(newest_change);
    files.chain(deeper).max()
}

/// Places that can never be cleaned, whatever any rule says: the top of a drive and the folders of
/// Windows, programs and users themselves. A second wall behind [`classify`].
pub fn is_protected(path: &str) -> bool {
    const TOP: &[&str] = &[
        "Windows",
        "Program Files",
        "Program Files (x86)",
        "ProgramData",
        "Users",
        "System Volume Information",
        "$Recycle.Bin",
        "Recovery",
        "Boot",
        "EFI",
        "pagefile.sys",
        "hiberfil.sys",
        "swapfile.sys",
    ];
    let below = below_drive(path);
    let named = |index: usize, names: &[&str]| {
        below
            .get(index)
            .is_some_and(|part| names.iter().any(|n| n.eq_ignore_ascii_case(part)))
    };
    let top = below.is_empty() || (below.len() == 1 && named(0, TOP));
    // A user's profile itself, and the folders Windows keeps in it.
    let profile = named(0, &["Users"])
        && (below.len() == 2
            || (below.len() == 3 && named(2, &["AppData", "Desktop", "Documents", "Downloads"])));
    // Never anything inside these parts of Windows.
    let system =
        below.len() >= 2 && named(0, &["Windows"]) && named(1, &["WinSxS", "System32", "SysWOW64"]);
    top || profile || system
}

/// What came of a clean-up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// Things now in the Recycle Bin.
    pub recycled: u64,
    pub recycled_bytes: u64,
    /// Things left alone: changed since the scan, in use, or no longer allowed.
    pub skipped: u64,
}

/// Sends the `chosen` candidates to the Recycle Bin, each checked again first. `now` is in seconds
/// since 1970, `on_fixed_drive` tells whether a drive root (`C:\\`) is a fixed disk, and `send` hands
/// the paths to the Recycle Bin (on Windows, [`to_recycle_bin`]). A path still there afterwards
/// counts as skipped.
pub fn recycle(
    chosen: &[&Candidate],
    now: u64,
    on_fixed_drive: impl Fn(&str) -> bool,
    send: impl FnOnce(&[PathBuf]),
) -> Outcome {
    recycle_at(
        chosen,
        now,
        &on_fixed_drive,
        &|path| PathBuf::from(path),
        send,
    )
}

/// [`recycle`], with `place` turning a candidate's Windows path into its place on this disk. In the
/// program the two are the same; tests map `C:\\…` onto folders they made.
fn recycle_at(
    chosen: &[&Candidate],
    now: u64,
    on_fixed_drive: &dyn Fn(&str) -> bool,
    place: &dyn Fn(&str) -> PathBuf,
    send: impl FnOnce(&[PathBuf]),
) -> Outcome {
    let mut outcome = Outcome::default();
    let mut ready: Vec<(&Candidate, PathBuf)> = Vec::new();
    for candidate in chosen {
        let real = place(&candidate.path);
        if still_fine(candidate, &real, now, on_fixed_drive) {
            ready.push((candidate, real));
        } else {
            outcome.skipped += 1;
        }
    }
    if ready.is_empty() {
        return outcome;
    }
    let paths: Vec<PathBuf> = ready.iter().map(|(_, path)| path.clone()).collect();
    send(&paths);
    for (candidate, path) in ready {
        if std::fs::symlink_metadata(&path).is_err() {
            outcome.recycled += 1;
            outcome.recycled_bytes += candidate.bytes;
        } else {
            outcome.skipped += 1;
        }
    }
    outcome
}

/// The second check, just before the Recycle Bin: the Windows path must still be allowed, and the
/// thing at `real` must still be what the plan saw.
fn still_fine(
    candidate: &Candidate,
    real: &Path,
    now: u64,
    on_fixed_drive: &dyn Fn(&str) -> bool,
) -> bool {
    let Some(drive) = candidate.path.get(..3) else {
        return false;
    };
    let lettered = drive.as_bytes()[0].is_ascii_alphabetic() && drive.ends_with(":\\");
    if !lettered || !on_fixed_drive(drive) || is_protected(&candidate.path) {
        return false;
    }
    let class = classify(&below_drive(&candidate.path), candidate.is_folder);
    if Group::of(class) != Some(candidate.group) {
        return false;
    }
    // `symlink_metadata` does not follow links; on Windows `is_symlink` is true for junctions too.
    let Ok(meta) = std::fs::symlink_metadata(real) else {
        return false;
    };
    if meta.file_type().is_symlink() || meta.is_dir() != candidate.is_folder {
        return false;
    }
    if candidate.is_folder {
        return true;
    }
    let changed = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    old_enough(candidate.group, changed, now)
}

/// Moves `paths` to the Recycle Bin with Windows' own file operation, allowing undo. Windows asks the
/// person itself if anything could not go to the Recycle Bin and would be deleted for good; files
/// in use are skipped without a question.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn to_recycle_bin(paths: &[PathBuf]) {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
    };
    use windows::core::PCWSTR;

    // Every path ends with a NUL, and the list with one more.
    let mut from: Vec<u16> = Vec::new();
    for path in paths {
        from.extend(path.as_os_str().encode_wide());
        from.push(0);
    }
    from.push(0);
    let flags =
        FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT;
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        // The flags all fit the 16-bit field of this structure.
        fFlags: flags.0 as u16,
        ..Default::default()
    };
    // SAFETY: `from` is a double-NUL-terminated list that outlives the call, and the rest of the
    // structure is zeroed as the call expects. The result is read back from the disk, not from here.
    let _ = unsafe { SHFileOperationW(&mut operation) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 60 * 60;
    const NOW: u64 = 1_800_000_000;

    fn file(name: &str, bytes: u64, age_days: u64) -> FileNode {
        FileNode {
            name: name.to_owned(),
            bytes,
            modified: Some(NOW - age_days * DAY),
            accessed: None,
        }
    }

    fn folder(name: &str, files: Vec<FileNode>, folders: Vec<FolderNode>) -> FolderNode {
        let bytes = files.iter().map(|f| f.bytes).sum::<u64>()
            + folders.iter().map(|f| f.bytes).sum::<u64>();
        FolderNode {
            name: name.to_owned(),
            bytes,
            file_count: 0,
            folder_count: 0,
            unreadable: false,
            files,
            folders,
        }
    }

    /// A drive with temp files old and new, a Chrome cache, installers, documents and Windows itself.
    fn drive() -> FolderNode {
        let temp = folder(
            "Temp",
            vec![file("old.log", 100, 30), file("new.log", 50, 1)],
            vec![
                folder("old-setup", vec![file("a.cab", 400, 20)], vec![]),
                folder(
                    "fresh-setup",
                    vec![file("b.cab", 300, 2), file("c.cab", 30, 40)],
                    vec![],
                ),
            ],
        );
        let cache = folder("Cache", vec![file("f_0001", 700, 0)], vec![]);
        let chrome = folder(
            "Chrome",
            vec![],
            vec![folder(
                "User Data",
                vec![],
                vec![folder("Default", vec![file("History", 90, 0)], vec![cache])],
            )],
        );
        let local = folder(
            "Local",
            vec![],
            vec![temp, folder("Google", vec![], vec![chrome])],
        );
        let downloads = folder(
            "Downloads",
            vec![file("setup.exe", 5_000, 400), file("movie.mkv", 9_000, 400)],
            vec![],
        );
        let documents = folder("Documents", vec![file("plan.docx", 20, 500)], vec![]);
        let artur = folder(
            "artur",
            vec![file("NTUSER.DAT", 10, 500)],
            vec![folder("AppData", vec![], vec![local]), downloads, documents],
        );
        let windows = folder(
            "Windows",
            vec![file("notepad.exe", 10, 900)],
            vec![folder("Temp", vec![file("cbs.log", 60, 10)], vec![])],
        );
        folder(
            "C:\\",
            vec![file("pagefile.sys", 9_999, 900)],
            vec![folder("Users", vec![], vec![artur]), windows],
        )
    }

    fn paths(plan: &[Candidate]) -> Vec<(&str, Group)> {
        plan.iter().map(|c| (c.path.as_str(), c.group)).collect()
    }

    #[test]
    fn offers_old_temp_files_caches_and_installers_only() {
        let found = plan(&drive(), "C:", &[], NOW);
        assert_eq!(
            paths(&found),
            [
                (r"C:\Users\artur\AppData\Local\Temp\old.log", Group::Temp),
                (r"C:\Users\artur\AppData\Local\Temp\old-setup", Group::Temp),
                (
                    r"C:\Users\artur\AppData\Local\Temp\fresh-setup\c.cab",
                    Group::Temp
                ),
                (
                    r"C:\Users\artur\AppData\Local\Google\Chrome\User Data\Default\Cache",
                    Group::Caches
                ),
                (r"C:\Users\artur\Downloads\setup.exe", Group::Installers),
                (r"C:\Windows\Temp\cbs.log", Group::Temp),
            ]
        );
        let ids: Vec<usize> = found.iter().map(|c| c.id).collect();
        assert_eq!(ids, [0, 1, 2, 3, 4, 5]);
        assert!(found[1].is_folder && !found[0].is_folder);
        assert_eq!(found[1].bytes, 400);
    }

    #[test]
    fn groups_the_plan_for_the_screen() {
        let found = plan(&drive(), "C:", &[], NOW);
        let groups = summarize(&found, 2);
        let names: Vec<Group> = groups.iter().map(|g| g.group).collect();
        assert_eq!(names, [Group::Temp, Group::Caches, Group::Installers]);
        let temp = &groups[0];
        assert_eq!(temp.bytes, 100 + 400 + 30 + 60);
        assert_eq!(temp.ids.len(), 4);
        // The biggest two, biggest first.
        let sizes: Vec<u64> = temp.items.iter().map(|c| c.bytes).collect();
        assert_eq!(sizes, [400, 100]);
        assert!(!groups[2].on_by_default);
        assert!(summarize(&[], 5).is_empty());
    }

    #[test]
    fn installers_wait_for_the_person() {
        assert!(Group::Temp.on_by_default());
        assert!(Group::Caches.on_by_default());
        assert!(!Group::Installers.on_by_default());
    }

    #[test]
    fn a_temp_item_of_unknown_age_stays() {
        assert!(!old_enough(Group::Temp, None, NOW));
        assert!(old_enough(Group::Temp, Some(NOW - 8 * DAY), NOW));
        assert!(!old_enough(Group::Temp, Some(NOW - 6 * DAY), NOW));
        assert!(old_enough(Group::Caches, None, NOW));
    }

    #[test]
    fn protected_places_are_never_offered() {
        for path in [
            r"C:\",
            r"C:\Windows",
            r"D:\Program Files (x86)",
            r"C:\ProgramData",
            r"C:\Users",
            r"C:\Users\artur",
            r"C:\Users\artur\AppData",
            r"C:\Users\artur\Downloads",
            r"C:\Windows\WinSxS\x",
            r"C:\Windows\System32\drivers",
            r"C:\pagefile.sys",
            r"C:\$Recycle.Bin",
        ] {
            assert!(is_protected(path), "{path}");
        }
        for path in [
            r"C:\Users\artur\AppData\Local\Temp\a.log",
            r"C:\Users\artur\Downloads\setup.exe",
            r"C:\Windows\Temp\cbs.log",
            r"D:\Games",
        ] {
            assert!(!is_protected(path), "{path}");
        }
    }

    /// Files for Windows-style paths (`C:\…`), made under the test's own temp folder: the second
    /// check reads the real files, while the rules see the Windows path.
    struct Fake {
        root: tempfile::TempDir,
    }

    impl Fake {
        fn new() -> Self {
            Fake {
                root: tempfile::tempdir().expect("temp dir"),
            }
        }

        /// Makes the file for the Windows path `windows` and returns its real place.
        fn make(&self, windows: &str, age_days: u64) -> PathBuf {
            let real = self.real(windows);
            std::fs::create_dir_all(real.parent().expect("parent")).expect("mkdir");
            std::fs::write(&real, b"x").expect("write");
            let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(NOW - age_days * DAY);
            std::fs::File::options()
                .write(true)
                .open(&real)
                .and_then(|f| f.set_modified(when))
                .expect("set time");
            real
        }

        fn real(&self, windows: &str) -> PathBuf {
            let below = below_drive(windows);
            below
                .iter()
                .fold(self.root.path().to_path_buf(), |p, part| p.join(part))
        }
    }

    fn temp_candidate(id: usize, windows: &str) -> Candidate {
        Candidate {
            id,
            group: Group::Temp,
            path: windows.to_owned(),
            is_folder: false,
            bytes: 1,
            newest: Some(NOW - 30 * DAY),
        }
    }

    #[test]
    fn checks_every_path_again_before_the_recycle_bin() {
        let fake = Fake::new();
        let old = r"C:\Users\a\AppData\Local\Temp\old.log";
        let young = r"C:\Users\a\AppData\Local\Temp\young.log";
        let gone = r"C:\Users\a\AppData\Local\Temp\gone.log";
        fake.make(old, 30);
        fake.make(young, 1); // changed since the scan
        let protected = temp_candidate(3, r"C:\Windows");
        let moved = Candidate {
            path: r"C:\Users\a\Documents\x.log".to_owned(),
            ..temp_candidate(4, "")
        };
        let candidates = [
            temp_candidate(0, old),
            temp_candidate(1, young),
            temp_candidate(2, gone),
            protected,
            moved,
        ];
        let chosen: Vec<&Candidate> = candidates.iter().collect();
        let mut sent = Vec::new();
        let outcome = recycle_mapped(&fake, &chosen, |paths| sent.extend_from_slice(paths));
        assert_eq!(sent, [fake.real(old)]);
        // The fake Recycle Bin removed it.
        assert_eq!(
            outcome,
            Outcome {
                recycled: 1,
                recycled_bytes: 1,
                skipped: 4
            }
        );
    }

    #[test]
    fn nothing_goes_from_a_drive_that_is_not_fixed() {
        let fake = Fake::new();
        let old = r"E:\Users\a\AppData\Local\Temp\old.log";
        fake.make(old, 30);
        let candidate = temp_candidate(0, old);
        let outcome = recycle_on(&fake, &[&candidate], |_| false, |_| panic!("must not send"));
        assert_eq!(outcome.skipped, 1);
    }

    #[test]
    fn a_link_is_never_followed_into() {
        let fake = Fake::new();
        let target = fake.make(r"C:\Users\a\Documents\keep.txt", 30);
        let link = r"C:\Users\a\AppData\Local\Temp\link.log";
        let real = fake.real(link);
        std::fs::create_dir_all(real.parent().expect("parent")).expect("mkdir");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &real).expect("symlink");
        #[cfg(windows)]
        if std::os::windows::fs::symlink_file(&target, &real).is_err() {
            return; // creating symbolic links needs a right this machine may not give
        }
        let candidate = temp_candidate(0, link);
        let outcome = recycle_mapped(&fake, &[&candidate], |_| panic!("must not send"));
        assert_eq!(outcome.skipped, 1);
        assert!(target.exists());
    }

    /// Runs `recycle` with the candidates' Windows paths mapped onto the test's folder, every drive
    /// fixed, and a fake Recycle Bin that removes what it is sent.
    fn recycle_mapped(
        fake: &Fake,
        chosen: &[&Candidate],
        record: impl FnOnce(&[PathBuf]),
    ) -> Outcome {
        recycle_on(fake, chosen, |_| true, record)
    }

    fn recycle_on(
        fake: &Fake,
        chosen: &[&Candidate],
        fixed: impl Fn(&str) -> bool,
        record: impl FnOnce(&[PathBuf]),
    ) -> Outcome {
        recycle_at(
            chosen,
            NOW,
            &fixed,
            &|windows| fake.real(windows),
            |paths| {
                record(paths);
                for path in paths {
                    std::fs::remove_file(path).expect("fake recycle bin");
                }
            },
        )
    }
}
