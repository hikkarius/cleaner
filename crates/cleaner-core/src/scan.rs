//! Scanning a folder or a whole drive without administrator rights: a parallel walk of the folders.
//!
//! The scan only reads. It never follows symbolic links or junctions, so nothing is counted twice and
//! nothing outside the scanned folder is reached. Folders it may not read are counted, not fatal.

use rayon::prelude::*;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// How far a running scan has got. Shared between the scan and whoever shows its progress.
#[derive(Debug, Default)]
pub struct ScanProgress {
    files: AtomicU64,
    folders: AtomicU64,
    bytes: AtomicU64,
    skipped: AtomicU64,
    cancelled: AtomicBool,
}

/// A copy of the counters at one moment, for the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProgressSnapshot {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    pub skipped: u64,
}

impl ScanProgress {
    pub fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            files: self.files.load(Ordering::Relaxed),
            folders: self.folders.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            skipped: self.skipped.load(Ordering::Relaxed),
        }
    }

    /// Asks the scan to stop as soon as it can.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

/// One file in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileNode {
    pub name: String,
    pub bytes: u64,
    /// Last change, in seconds since 1970 (UTC); `None` when Windows does not say.
    pub modified: Option<u64>,
}

/// One folder in the tree, with everything under it already added up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderNode {
    pub name: String,
    /// All files under this folder, at any depth.
    pub bytes: u64,
    pub file_count: u64,
    pub folder_count: u64,
    /// True when this folder itself could not be read; its contents are then missing.
    pub unreadable: bool,
    pub files: Vec<FileNode>,
    pub folders: Vec<FolderNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError {
    /// The folder to scan does not exist or is not a folder.
    NotAFolder,
    /// `ScanProgress::cancel` was called.
    Cancelled,
}

/// Scans `root` and everything under it. Reports progress through `progress` while it runs.
pub fn scan(root: &Path, progress: &ScanProgress) -> Result<FolderNode, ScanError> {
    let meta = fs::symlink_metadata(root).map_err(|_| ScanError::NotAFolder)?;
    if !meta.is_dir() {
        return Err(ScanError::NotAFolder);
    }
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.to_string_lossy().into_owned());
    let tree = scan_folder(root, name, progress);
    if progress.is_cancelled() {
        return Err(ScanError::Cancelled);
    }
    Ok(tree)
}

fn scan_folder(path: &Path, name: String, progress: &ScanProgress) -> FolderNode {
    progress.folders.fetch_add(1, Ordering::Relaxed);
    let mut folder = FolderNode {
        name,
        bytes: 0,
        file_count: 0,
        folder_count: 0,
        unreadable: false,
        files: Vec::new(),
        folders: Vec::new(),
    };
    if progress.is_cancelled() {
        return folder;
    }
    let Ok(entries) = fs::read_dir(path) else {
        folder.unreadable = true;
        progress.skipped.fetch_add(1, Ordering::Relaxed);
        return folder;
    };

    let mut subfolders = Vec::new();
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // Symbolic links and junctions point elsewhere: never follow them.
        if kind.is_symlink() {
            continue;
        }
        let entry_name = entry.file_name().to_string_lossy().into_owned();
        if kind.is_dir() {
            subfolders.push((entry.path(), entry_name));
        } else if let Ok(meta) = entry.metadata() {
            let bytes = meta.len();
            progress.files.fetch_add(1, Ordering::Relaxed);
            progress.bytes.fetch_add(bytes, Ordering::Relaxed);
            folder.files.push(FileNode {
                name: entry_name,
                bytes,
                modified: meta.modified().ok().and_then(seconds_since_epoch),
            });
        }
    }

    folder.folders = subfolders
        .into_par_iter()
        .map(|(sub_path, sub_name)| scan_folder(&sub_path, sub_name, progress))
        .collect();

    folder.file_count = folder.files.len() as u64;
    folder.bytes = folder.files.iter().map(|f| f.bytes).sum();
    for sub in &folder.folders {
        folder.bytes += sub.bytes;
        folder.file_count += sub.file_count;
        folder.folder_count += 1 + sub.folder_count;
    }
    folder
}

/// One entry directly inside the scanned folder: a folder with all it holds, or a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub name: String,
    pub bytes: u64,
    pub is_folder: bool,
}

/// What the window shows when a scan is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanSummary {
    pub root: String,
    pub bytes: u64,
    pub file_count: u64,
    pub folder_count: u64,
    /// Folders that could not be read (usually system folders without administrator rights).
    pub skipped: u64,
    pub elapsed_ms: u64,
    /// The biggest entries directly inside the scanned folder, biggest first.
    pub largest: Vec<Item>,
}

impl ScanSummary {
    pub fn new(
        root: String,
        tree: &FolderNode,
        progress: &ScanProgress,
        elapsed_ms: u64,
        limit: usize,
    ) -> Self {
        Self {
            root,
            bytes: tree.bytes,
            file_count: tree.file_count,
            folder_count: tree.folder_count,
            skipped: progress.snapshot().skipped,
            elapsed_ms,
            largest: largest_items(tree, limit),
        }
    }
}

/// The `limit` biggest folders and files directly inside `folder`, biggest first; ties by name.
pub fn largest_items(folder: &FolderNode, limit: usize) -> Vec<Item> {
    let folders = folder.folders.iter().map(|f| Item {
        name: f.name.clone(),
        bytes: f.bytes,
        is_folder: true,
    });
    let files = folder.files.iter().map(|f| Item {
        name: f.name.clone(),
        bytes: f.bytes,
        is_folder: false,
    });
    let mut items: Vec<Item> = folders.chain(files).collect();
    items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    items.truncate(limit);
    items
}

fn seconds_since_epoch(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn write(path: &Path, bytes: usize) {
        let mut file = File::create(path).expect("create test file");
        file.write_all(&vec![b'x'; bytes]).expect("write test file");
    }

    /// root/a.bin (10), root/docs/b.txt (5), root/docs/deep/c.txt (7), root/empty/
    fn sample() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        write(&dir.path().join("a.bin"), 10);
        fs::create_dir_all(dir.path().join("docs/deep")).expect("mkdir");
        fs::create_dir(dir.path().join("empty")).expect("mkdir");
        write(&dir.path().join("docs/b.txt"), 5);
        write(&dir.path().join("docs/deep/c.txt"), 7);
        dir
    }

    fn child<'a>(folder: &'a FolderNode, name: &str) -> &'a FolderNode {
        folder
            .folders
            .iter()
            .find(|f| f.name == name)
            .expect("subfolder")
    }

    #[test]
    fn adds_up_sizes_and_counts_at_every_level() {
        let dir = sample();
        let progress = ScanProgress::default();
        let tree = scan(dir.path(), &progress).expect("scans");

        assert_eq!(tree.bytes, 22);
        assert_eq!(tree.file_count, 3);
        assert_eq!(tree.folder_count, 3);
        let docs = child(&tree, "docs");
        assert_eq!((docs.bytes, docs.file_count, docs.folder_count), (12, 2, 1));
        assert_eq!(child(docs, "deep").bytes, 7);
        assert_eq!(child(&tree, "empty").bytes, 0);
    }

    #[test]
    fn progress_matches_the_tree() {
        let dir = sample();
        let progress = ScanProgress::default();
        scan(dir.path(), &progress).expect("scans");
        let snap = progress.snapshot();
        assert_eq!(snap.files, 3);
        assert_eq!(snap.bytes, 22);
        assert_eq!(snap.folders, 4); // root, docs, deep, empty
        assert_eq!(snap.skipped, 0);
    }

    #[test]
    fn lists_the_biggest_entries_first() {
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let items = largest_items(&tree, 2);
        assert_eq!(
            items,
            vec![
                Item {
                    name: "docs".into(),
                    bytes: 12,
                    is_folder: true
                },
                Item {
                    name: "a.bin".into(),
                    bytes: 10,
                    is_folder: false
                },
            ]
        );
    }

    #[test]
    fn summary_carries_the_totals() {
        let dir = sample();
        let progress = ScanProgress::default();
        let tree = scan(dir.path(), &progress).expect("scans");
        let summary = ScanSummary::new("X:\\".into(), &tree, &progress, 42, 10);
        assert_eq!(
            (summary.bytes, summary.file_count, summary.folder_count),
            (22, 3, 3)
        );
        assert_eq!((summary.skipped, summary.elapsed_ms), (0, 42));
        assert_eq!(summary.largest.len(), 3);
    }

    #[test]
    fn records_when_a_file_changed() {
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let file = tree.files.iter().find(|f| f.name == "a.bin").expect("file");
        assert!(file.modified.is_some_and(|s| s > 1_600_000_000));
    }

    #[test]
    fn refuses_a_file_or_a_missing_path() {
        let dir = sample();
        let progress = ScanProgress::default();
        assert_eq!(
            scan(&dir.path().join("a.bin"), &progress),
            Err(ScanError::NotAFolder)
        );
        assert_eq!(
            scan(&dir.path().join("nope"), &progress),
            Err(ScanError::NotAFolder)
        );
    }

    #[test]
    fn stops_when_cancelled() {
        let dir = sample();
        let progress = ScanProgress::default();
        progress.cancel();
        assert_eq!(scan(dir.path(), &progress), Err(ScanError::Cancelled));
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_links() {
        let dir = sample();
        let outside = tempfile::tempdir().expect("temp dir");
        write(&outside.path().join("big.bin"), 1000);
        std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).expect("symlink");

        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        assert_eq!(tree.bytes, 22);
        assert!(tree.folders.iter().all(|f| f.name != "link"));
    }

    #[cfg(unix)]
    #[test]
    fn counts_unreadable_folders_and_goes_on() {
        use std::os::unix::fs::PermissionsExt;
        let dir = sample();
        let locked = dir.path().join("locked");
        fs::create_dir(&locked).expect("mkdir");
        write(&locked.join("hidden.bin"), 50);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");

        let progress = ScanProgress::default();
        let tree = scan(dir.path(), &progress);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod back");

        let tree = tree.expect("scans");
        // root can read every folder, so this check only means something for other users.
        if child(&tree, "locked").unreadable {
            assert_eq!(progress.snapshot().skipped, 1);
            assert_eq!(tree.bytes, 22);
        }
    }

    #[cfg(windows)]
    #[test]
    fn does_not_follow_directory_symlinks() {
        let dir = sample();
        let outside = tempfile::tempdir().expect("temp dir");
        write(&outside.path().join("big.bin"), 1000);
        // A directory symlink needs no admin rights in Developer Mode; skip quietly when it is not allowed.
        if std::os::windows::fs::symlink_dir(outside.path(), dir.path().join("link")).is_ok() {
            let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
            assert_eq!(tree.bytes, 22);
        }
    }
}
