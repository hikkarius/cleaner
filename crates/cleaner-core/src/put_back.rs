//! Puts things of a past clean-up back from the Recycle Bin to where they were.
//!
//! Windows keeps each recycled thing in `$Recycle.Bin\<account>` as `$R…`, with a small `$I…` file next
//! to it that says where it came from and when it went. Nothing is ever overwritten: if there is
//! something at the old place already, the thing stays in the Recycle Bin.

use crate::history::{Gone, Record};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// A clean-up is written down when it ends, so its things went up to this many seconds earlier.
const LONGEST: u64 = 24 * 60 * 60;
/// The clock of the file system and the program's may differ by this much, in seconds.
const CLOCKS: u64 = 2;

/// One thing in the Recycle Bin.
#[derive(Debug)]
struct Kept {
    /// When it went there, seconds since 1970.
    deleted: u64,
    info: PathBuf,
    content: PathBuf,
}

/// What the Recycle Bins of some drives hold, by the lowercase path each thing had.
#[derive(Debug, Default)]
pub struct Bin(HashMap<String, Vec<Kept>>);

impl Bin {
    /// Reads the Recycle Bins of the drives that `records` speak of. Only this account's own can be
    /// read, unless the program has administrator rights.
    pub fn of(records: &[Record]) -> Bin {
        let paths = records.iter().flat_map(|r| &r.biggest).map(|g| &g.path);
        let roots: HashSet<String> = paths
            .filter_map(|path| path.get(..3).map(str::to_uppercase))
            .collect();
        let mut bin = Bin::default();
        for root in roots {
            bin.read(&Path::new(&root).join("$Recycle.Bin"));
        }
        bin
    }

    /// Adds what the folder `bins` holds; what can't be read is passed over.
    fn read(&mut self, bins: &Path) {
        let entries = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
        for file in entries(bins).flat_map(|account| entries(&account.path())) {
            let name = file.file_name();
            let Some(rest) = name.to_str().and_then(|n| n.strip_prefix("$I")) else {
                continue;
            };
            let info = file.path();
            let content = info.with_file_name(format!("$R{rest}"));
            let known = fs::read(&info).ok().and_then(|bytes| parse(&bytes));
            if let Some((path, deleted)) = known
                && content.symlink_metadata().is_ok()
            {
                self.0.entry(path.to_lowercase()).or_default().push(Kept {
                    deleted,
                    info,
                    content,
                });
            }
        }
    }

    /// The thing that went from `path` in the clean-up written down at `at`.
    fn find(&self, path: &str, at: u64) -> Option<&Kept> {
        let then = at.saturating_sub(LONGEST)..=at + CLOCKS;
        self.0
            .get(&path.to_lowercase())?
            .iter()
            .filter(|kept| then.contains(&kept.deleted))
            .max_by_key(|kept| kept.deleted)
    }

    /// How many things of `record` are still here.
    pub fn count(&self, record: &Record) -> u64 {
        let here = |gone: &&Gone| self.find(&gone.path, record.at).is_some();
        record.biggest.iter().filter(here).count() as u64
    }
}

/// Where the thing of an `$I` file was, and when it went. The file holds little-endian numbers: the
/// version (8 bytes), the size (8), the time (8, in 100 ns since 1601), then the path in UTF-16: up to 260
/// units in version 1, and with its length before it (4 bytes) in version 2, that of Windows 10 and 11.
fn parse(bytes: &[u8]) -> Option<(String, u64)> {
    let number = |at: usize| Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?));
    let path = match number(0)? {
        1 => bytes.get(24..)?,
        2 => bytes.get(28..)?,
        _ => return None,
    };
    let units: Vec<u16> = path
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    let path = String::from_utf16(&units).ok()?;
    let seconds = (number(16)? / 10_000_000).checked_sub(11_644_473_600)?;
    (!path.is_empty()).then_some((path, seconds))
}

/// What came of putting things back.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct PutBack {
    pub count: u64,
    pub bytes: u64,
    /// No more in the Recycle Bin: it was emptied, or they are back already.
    pub missing: u64,
    /// Something is at their place already.
    pub taken: u64,
    /// Windows did not let them be moved.
    pub failed: u64,
    /// The clean-up was so big that their names were not kept.
    pub unnamed: u64,
}

/// Puts the things of `record` back from `bin`.
pub fn put_back(record: &Record, bin: &Bin) -> PutBack {
    put_back_at(record, bin, &|path| PathBuf::from(path))
}

/// [`put_back`], with `place` turning a Windows path into its place on this disk, for tests.
fn put_back_at(record: &Record, bin: &Bin, place: &dyn Fn(&str) -> PathBuf) -> PutBack {
    let mut done = PutBack {
        unnamed: record.count.saturating_sub(record.biggest.len() as u64),
        ..PutBack::default()
    };
    let mut things: Vec<&Gone> = record.biggest.iter().collect();
    // A folder before what had gone from it earlier: made only to hold that, it would be in the way.
    things.sort_by_key(|gone| gone.path.matches('\\').count());
    for gone in things {
        let Some(kept) = bin.find(&gone.path, record.at) else {
            done.missing += 1;
            continue;
        };
        match put(kept, &place(&gone.path)) {
            Ok(()) => {
                done.count += 1;
                done.bytes += gone.bytes;
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => done.taken += 1,
            Err(e) if e.kind() == ErrorKind::NotFound => done.missing += 1,
            Err(_) => done.failed += 1,
        }
    }
    done
}

fn put(kept: &Kept, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    move_to_free(&kept.content, to)?;
    // Only a note about what is no more in the Recycle Bin; Windows passes over one that stays.
    let _ = fs::remove_file(&kept.info);
    Ok(())
}

/// Moves within one drive; fails if anything is at `to` already.
#[cfg(windows)]
#[allow(unsafe_code)]
fn move_to_free(from: &Path, to: &Path) -> io::Result<()> {
    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    use windows_core::HSTRING;
    // The prefix lifts the limit of 260 characters.
    let long = |path: &Path| HSTRING::from(format!(r"\\?\{}", path.display()));
    let (from, to) = (long(from), long(to));
    // SAFETY: both strings outlive the call. With no flags Windows never replaces a file.
    unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) }.map_err(|_| io::Error::last_os_error())
}

#[cfg(not(windows))]
fn move_to_free(from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::below_drive;

    const AT: u64 = 1_798_600_000;

    /// An `$I` file as Windows 10 and 11 write it.
    fn info(path: &str, deleted: u64) -> Vec<u8> {
        let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut bytes = Vec::new();
        bytes.extend(2u64.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(((deleted + 11_644_473_600) * 10_000_000).to_le_bytes());
        bytes.extend((units.len() as u32).to_le_bytes());
        bytes.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        bytes
    }

    struct Disk(tempfile::TempDir);

    impl Disk {
        fn new() -> Disk {
            let disk = Disk(tempfile::tempdir().expect("temp dir"));
            fs::create_dir_all(disk.own_bin()).expect("mkdir");
            disk
        }

        fn own_bin(&self) -> PathBuf {
            self.0.path().join("$Recycle.Bin").join("S-1-5-21")
        }

        fn real(&self, windows: &str) -> PathBuf {
            let parts = below_drive(windows);
            parts
                .iter()
                .fold(self.0.path().to_path_buf(), |path, part| path.join(part))
        }

        /// A recycled file with `text` in it.
        fn recycled(&self, id: &str, path: &str, deleted: u64, text: &str) {
            let bin = self.own_bin();
            fs::write(bin.join(format!("$I{id}")), info(path, deleted)).expect("write");
            fs::write(bin.join(format!("$R{id}")), text).expect("write");
        }

        fn bin(&self) -> Bin {
            let mut bin = Bin::default();
            bin.read(&self.0.path().join("$Recycle.Bin"));
            bin
        }

        fn put_back(&self, record: &Record) -> PutBack {
            put_back_at(record, &self.bin(), &|path| self.real(path))
        }
    }

    fn record(paths: &[&str]) -> Record {
        let gone = paths.iter().map(|path| Gone {
            path: (*path).to_owned(),
            bytes: 10,
        });
        Record::new(AT, gone.collect()).expect("record")
    }

    #[test]
    fn reads_the_notes_of_windows() {
        let path = r"C:\Фільми\a.mkv";
        assert_eq!(parse(&info(path, AT)), Some((path.to_owned(), AT)));
        // Version 1 has no length and a fixed room for the path.
        let mut old = info(path, AT);
        old[0] = 1;
        old.drain(24..28);
        old.resize(544, 0);
        assert_eq!(parse(&old), Some((path.to_owned(), AT)));
        for broken in [&b""[..], &info(path, AT)[..20], &[9; 60]] {
            assert_eq!(parse(broken), None);
        }
    }

    #[test]
    fn things_go_back_to_where_they_were() {
        let disk = Disk::new();
        let film = r"C:\Films\deep\a.mkv";
        disk.recycled("AAA.mkv", film, AT - 5, "film");
        let record = record(&[film]);
        assert_eq!(disk.bin().count(&record), 1);
        let done = disk.put_back(&record);
        assert_eq!((done.count, done.bytes, done.missing), (1, 10, 0));
        assert_eq!(fs::read_to_string(disk.real(film)).expect("read"), "film");
        assert_eq!(fs::read_dir(disk.own_bin()).expect("bin").count(), 0);
        // A second time there is nothing to put back.
        assert_eq!(disk.bin().count(&record), 0);
        assert_eq!(disk.put_back(&record).missing, 1);
    }

    #[test]
    fn nothing_is_overwritten() {
        let disk = Disk::new();
        let film = r"C:\a.mkv";
        disk.recycled("AAA.mkv", film, AT, "old");
        fs::write(disk.real(film), "new").expect("write");
        assert_eq!(disk.put_back(&record(&[film])).taken, 1);
        assert_eq!(fs::read_to_string(disk.real(film)).expect("read"), "new");
        assert_eq!(disk.bin().count(&record(&[film])), 1, "still in the bin");
    }

    #[test]
    fn each_clean_up_has_its_own_things() {
        let disk = Disk::new();
        let film = r"C:\a.mkv";
        disk.recycled("AAA.mkv", film, AT - 60, "this one");
        disk.recycled("BBB.mkv", film, AT - 90, "earlier");
        disk.recycled("CCC.mkv", film, AT + 600, "later");
        assert_eq!(disk.put_back(&record(&[r"c:\A.mkv"])).count, 1);
        let back = fs::read_to_string(disk.real(r"C:\A.mkv")).expect("read");
        assert_eq!(back, "this one");
    }

    #[test]
    fn a_folder_goes_back_before_what_was_in_it() {
        let disk = Disk::new();
        disk.recycled("AAA.mkv", r"C:\Films\a.mkv", AT - 9, "a");
        fs::write(disk.own_bin().join("$IBBB"), info(r"C:\Films", AT - 5)).expect("write");
        let films = disk.own_bin().join("$RBBB");
        fs::create_dir(&films).expect("mkdir");
        fs::write(films.join("b.mkv"), "b").expect("write");
        let done = disk.put_back(&record(&[r"C:\Films\a.mkv", r"C:\Films"]));
        assert_eq!((done.count, done.taken), (2, 0));
        assert!(disk.real(r"C:\Films\a.mkv").exists());
        assert!(disk.real(r"C:\Films\b.mkv").exists());
    }
}
