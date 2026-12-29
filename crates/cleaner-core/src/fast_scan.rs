//! The fast scan of a whole NTFS drive: it reads the drive's table of files (the MFT) directly,
//! instead of opening every folder.
//!
//! It needs administrator rights. Without them, for a folder rather than a whole drive, or on a drive
//! that is not NTFS, [`scan_best`] uses the folder walk of [`crate::scan`] instead.
//!
//! The table holds every file, system folders included, so nothing is skipped. Junctions and symbolic
//! links are left out, as the folder walk leaves them out: they point elsewhere. A file with several hard
//! links (common in `C:\Windows`) is counted once, under its first name; the folder walk counts it
//! under every name. The table can lag a few seconds behind the newest changes, which Windows has not
//! written to the disk yet.

#[cfg(any(windows, test))]
use crate::scan::FileNode;
use crate::scan::{FolderNode, ScanError, ScanMethod, ScanProgress, scan};
#[cfg(any(windows, test))]
use std::collections::HashMap;
use std::path::Path;

/// Scans `root` the fastest way available, and says which way it was.
pub fn scan_best(
    root: &Path,
    progress: &ScanProgress,
) -> Result<(FolderNode, ScanMethod), ScanError> {
    #[cfg(windows)]
    if let Some(letter) = drive_letter(root)
        && crate::elevation::is_elevated()
    {
        match mft::read(letter, progress) {
            Ok(records) => {
                let tree = build_tree(
                    mft::ROOT_RECORD,
                    root.to_string_lossy().into_owned(),
                    records,
                );
                if progress.is_cancelled() {
                    return Err(ScanError::Cancelled);
                }
                return Ok((tree, ScanMethod::Fast));
            }
            Err(mft::ReadError::Cancelled) => return Err(ScanError::Cancelled),
            // Not NTFS, or the table could not be read: the walk still works.
            Err(mft::ReadError::Unavailable) => progress.reset_counts(),
        }
    }
    scan(root, progress).map(|tree| (tree, ScanMethod::Walk))
}

/// The letter of a whole drive written as `C:\`; `None` for anything else, a folder included. A bare
/// `C:` is left out on purpose: Windows reads it as the current folder on that drive.
#[cfg(any(windows, test))]
fn drive_letter(root: &Path) -> Option<char> {
    let text = root.to_str()?;
    let mut chars = text.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    match chars.as_str() {
        ":\\" => Some(letter.to_ascii_uppercase()),
        _ => None,
    }
}

/// One file or folder from the drive's table: its own number and its folder's number.
#[cfg(any(windows, test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    id: u64,
    parent: u64,
    name: String,
    is_folder: bool,
    /// What it takes on this disk.
    bytes: u64,
    /// What of it is only in the cloud.
    in_cloud: u64,
    modified: Option<u64>,
    accessed: Option<u64>,
}

/// Builds the folder tree under the folder numbered `root` from the table's records. Records that do
/// not reach `root` through their folders (NTFS's own hidden files, damaged entries) are left out.
#[cfg(any(windows, test))]
fn build_tree(root: u64, root_name: String, records: Vec<Record>) -> FolderNode {
    let mut children: HashMap<u64, Vec<usize>> = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        if record.id != root {
            children.entry(record.parent).or_default().push(index);
        }
    }
    let mut slots: Vec<Option<Record>> = records.into_iter().map(Some).collect();
    build_folder(root, root_name, &mut children, &mut slots)
}

/// Each record is taken out of `slots` once and each folder's children out of `children` once, so a
/// damaged table whose folders point at each other cannot make this loop.
#[cfg(any(windows, test))]
fn build_folder(
    id: u64,
    name: String,
    children: &mut HashMap<u64, Vec<usize>>,
    slots: &mut [Option<Record>],
) -> FolderNode {
    let mut folder = FolderNode {
        name,
        bytes: 0,
        in_cloud: 0,
        file_count: 0,
        folder_count: 0,
        unreadable: false,
        files: Vec::new(),
        folders: Vec::new(),
    };
    for index in children.remove(&id).unwrap_or_default() {
        let Some(record) = slots.get_mut(index).and_then(Option::take) else {
            continue;
        };
        if record.is_folder {
            let sub = build_folder(record.id, record.name, children, slots);
            folder.bytes += sub.bytes;
            folder.in_cloud += sub.in_cloud;
            folder.file_count += sub.file_count;
            folder.folder_count += 1 + sub.folder_count;
            folder.folders.push(sub);
        } else {
            folder.bytes += record.bytes;
            folder.in_cloud += record.in_cloud;
            folder.file_count += 1;
            folder.files.push(FileNode {
                name: record.name,
                bytes: record.bytes,
                in_cloud: record.in_cloud,
                modified: record.modified,
                accessed: record.accessed,
            });
        }
    }
    folder
}

/// Reading the table through the `ntfs-reader` crate. Windows only: it opens the raw drive.
#[cfg(windows)]
mod mft {
    use super::Record;
    use super::{kept_in_cloud, points_elsewhere};
    use crate::scan::{ScanProgress, split_cloud};
    use ntfs_reader::{ExtentLocation, MftScan, NtfsAttributeType, NtfsFile, Volume};

    /// The table's number for the drive's top folder.
    pub(super) const ROOT_RECORD: u64 = ntfs_reader::ROOT_RECORD;

    pub(super) enum ReadError {
        /// No rights, not an NTFS drive, or a read failed.
        Unavailable,
        Cancelled,
    }

    /// Every file and folder in the table of drive `letter`, counted into `progress` as found.
    /// The raw table is read a piece at a time and never held whole; what is kept is one record per
    /// file. The first full read inside `MftScan::new` has no progress and cannot be stopped.
    pub(super) fn read(letter: char, progress: &ScanProgress) -> Result<Vec<Record>, ReadError> {
        // The exact form the crate needs: with a trailing backslash Windows refuses it.
        let volume = Volume::new(format!(r"\\.\{letter}:")).map_err(|_| ReadError::Unavailable)?;
        let mut table = MftScan::new(volume).map_err(|_| ReadError::Unavailable)?;
        let mut records = Vec::new();
        while let Some(chunk) = table.next_chunk().map_err(|_| ReadError::Unavailable)? {
            if progress.is_cancelled() {
                return Err(ReadError::Cancelled);
            }
            for file in chunk.files() {
                // One record per file, under its first name: further hard links are not counted again.
                let Some(name) = file.hard_links().next() else {
                    continue;
                };
                let tag = reparse_tag(&file);
                if tag.is_some_and(points_elsewhere) {
                    continue;
                }
                let is_folder = file.is_directory();
                let times = file.standard_information();
                let size = if is_folder {
                    0
                } else {
                    file.data_streams()
                        .find(|stream| stream.name.is_none())
                        .map_or(0, |stream| stream.size)
                };
                let marks = times.as_ref().map_or(0, |info| info.file_attributes());
                let on_disk = (!is_folder && kept_in_cloud(tag, marks))
                    .then(|| on_disk(&file))
                    .flatten();
                let (bytes, in_cloud) = split_cloud(size, on_disk);
                let modified = times
                    .as_ref()
                    .and_then(|info| u64::try_from(info.modified().unix_timestamp()).ok());
                let accessed = times
                    .as_ref()
                    .and_then(|info| u64::try_from(info.accessed().unix_timestamp()).ok());
                if is_folder {
                    progress.add_folder();
                } else {
                    progress.add_file(bytes);
                }
                records.push(Record {
                    id: file.number(),
                    parent: name.parent_number(),
                    name: name.to_os_string().to_string_lossy().into_owned(),
                    is_folder,
                    bytes,
                    in_cloud,
                    modified,
                    accessed,
                });
            }
        }
        Ok(records)
    }

    /// The tag that says what a junction, a symbolic link, a cloud file and the like is. The reparse
    /// data starts with it. That data sits inside the record unless it is unusually long; then the tag
    /// is not read and the entry is kept, as an ordinary one.
    fn reparse_tag(file: &NtfsFile) -> Option<u32> {
        file.attributes()
            .find(|attribute| attribute.attribute_type() == Some(NtfsAttributeType::ReparsePoint))
            .and_then(|attribute| attribute.resident())
            .and_then(|data| data.first_chunk::<4>())
            .map(|tag| u32::from_le_bytes(*tag))
    }

    /// How much of the file's contents is on this disk; the parts still in the cloud have no place
    /// there. Reads only the table, never the file, so nothing is downloaded.
    fn on_disk(file: &NtfsFile) -> Option<u64> {
        let stream = file.open_stream(None).ok()?;
        Some(
            stream
                .extents()
                .iter()
                .filter(|extent| extent.location != ExtentLocation::Sparse)
                .map(|extent| extent.length)
                .sum(),
        )
    }
}

/// Whether a reparse tag marks an entry that stands for something elsewhere (a junction, a symbolic
/// link, a mount point): Microsoft's "name surrogate" bit, the same test Rust's `is_symlink` makes.
/// OneDrive's cloud files and app aliases carry tags without it and stay in, as in the folder walk.
#[cfg(any(windows, test))]
fn points_elsewhere(tag: u32) -> bool {
    tag & 0x2000_0000 != 0
}

/// Whether a file may be only partly on this disk: one that OneDrive or a like program manages (the
/// tag's fourth hex digit from the end differs between them), or one Windows marks as offline.
#[cfg(any(windows, test))]
fn kept_in_cloud(tag: Option<u32>, attributes: u32) -> bool {
    const CLOUD: u32 = 0x9000_001A;
    const OFFLINE: u32 = 0x1000;
    tag.is_some_and(|tag| tag & 0xFFFF_0FFF == CLOUD) || attributes & OFFLINE != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::find_folder;

    fn record(id: u64, parent: u64, name: &str, is_folder: bool, bytes: u64) -> Record {
        Record {
            id,
            parent,
            name: name.to_owned(),
            is_folder,
            bytes,
            in_cloud: 0,
            modified: Some(1_700_000_000 + id),
            accessed: None,
        }
    }

    /// 5 is the top: `docs` (30) holds `a.txt` and `old` (31) with `b.txt`; `big.iso` is at the top.
    fn sample() -> Vec<Record> {
        vec![
            record(40, 31, "b.txt", false, 7),
            record(30, 5, "docs", true, 0),
            record(41, 30, "a.txt", false, 3),
            record(31, 30, "old", true, 0),
            record(42, 5, "big.iso", false, 100),
        ]
    }

    #[test]
    fn adds_up_sizes_and_counts_at_every_level() {
        let tree = build_tree(5, "C:\\".into(), sample());
        assert_eq!(tree.name, "C:\\");
        assert_eq!(
            (tree.bytes, tree.file_count, tree.folder_count),
            (110, 3, 2)
        );
        let docs = find_folder(&tree, &["docs".into()]).expect("docs");
        assert_eq!((docs.bytes, docs.file_count, docs.folder_count), (10, 2, 1));
        let old = find_folder(&tree, &["docs".into(), "old".into()]).expect("old");
        assert_eq!((old.bytes, old.file_count), (7, 1));
        assert_eq!(old.files[0].modified, Some(1_700_000_040));
        assert!(!tree.unreadable);
    }

    #[test]
    fn adds_up_what_is_only_in_the_cloud() {
        let mut records = sample();
        let mut film = record(43, 31, "film.mp4", false, 0);
        film.in_cloud = 5_000;
        records.push(film);
        let tree = build_tree(5, "C:\\".into(), records);
        assert_eq!((tree.bytes, tree.in_cloud), (110, 5_000));
        let docs = find_folder(&tree, &["docs".into()]).expect("docs");
        assert_eq!((docs.bytes, docs.in_cloud), (10, 5_000));
    }

    #[test]
    fn knows_files_kept_in_the_cloud() {
        assert!(kept_in_cloud(Some(0x9000_001A), 0));
        assert!(kept_in_cloud(Some(0x9000_601A), 0)); // OneDrive's own number
        assert!(kept_in_cloud(None, 0x1000));
        assert!(!kept_in_cloud(Some(0x8000_0017), 0x20)); // compressed by Windows
        assert!(!kept_in_cloud(None, 0x20));
    }

    #[test]
    fn leaves_out_what_does_not_reach_the_top() {
        let mut records = sample();
        // NTFS's own folder `$Extend` (11) is not in the list, so its files hang in the air.
        records.push(record(50, 11, "$UsnJrnl", false, 1_000));
        // The top folder's own record points at itself.
        records.push(record(5, 5, ".", true, 0));
        let tree = build_tree(5, "C:\\".into(), records);
        assert_eq!(
            (tree.bytes, tree.file_count, tree.folder_count),
            (110, 3, 2)
        );
    }

    #[test]
    fn survives_folders_that_point_at_each_other() {
        let mut records = sample();
        // Damaged: 60 lives in 61 and 61 in 60, and neither reaches the top; 62 claims `docs` is inside it.
        records.push(record(60, 61, "loop-a", true, 0));
        records.push(record(61, 60, "loop-b", true, 0));
        records.push(record(30, 62, "docs-again", true, 0));
        let tree = build_tree(5, "C:\\".into(), records);
        assert_eq!(
            (tree.bytes, tree.file_count, tree.folder_count),
            (110, 3, 2)
        );
    }

    #[test]
    fn an_empty_table_gives_an_empty_top_folder() {
        let tree = build_tree(5, "D:\\".into(), Vec::new());
        assert_eq!((tree.bytes, tree.file_count, tree.folder_count), (0, 0, 0));
    }

    #[test]
    fn knows_a_whole_drive_from_a_folder() {
        assert_eq!(drive_letter(Path::new("C:\\")), Some('C'));
        assert_eq!(drive_letter(Path::new("d:\\")), Some('D'));
        assert_eq!(drive_letter(Path::new("C:")), None);
        assert_eq!(drive_letter(Path::new("C:\\Users")), None);
        assert_eq!(drive_letter(Path::new("\\\\server\\share")), None);
        assert_eq!(drive_letter(Path::new("1:\\")), None);
        assert_eq!(drive_letter(Path::new("")), None);
    }

    #[test]
    fn leaves_out_junctions_and_symbolic_links_only() {
        const MOUNT_POINT: u32 = 0xA000_0003; // junctions and mount points
        const SYMLINK: u32 = 0xA000_000C;
        const ONEDRIVE_FILE: u32 = 0x9000_001A; // IO_REPARSE_TAG_CLOUD
        const APP_ALIAS: u32 = 0x8000_001B; // IO_REPARSE_TAG_APPEXECLINK
        assert!(points_elsewhere(MOUNT_POINT));
        assert!(points_elsewhere(SYMLINK));
        assert!(!points_elsewhere(ONEDRIVE_FILE));
        assert!(!points_elsewhere(APP_ALIAS));
    }

    #[test]
    fn walks_the_folders_where_the_table_cannot_be_read() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("a.bin"), [0u8; 12]).expect("write");
        let progress = ScanProgress::default();
        let (tree, method) = scan_best(dir.path(), &progress).expect("scans");
        assert_eq!(method, ScanMethod::Walk);
        assert_eq!((tree.bytes, tree.file_count), (12, 1));
        assert_eq!(progress.snapshot().bytes, 12);
    }
}
