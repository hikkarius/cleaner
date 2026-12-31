//! Scanning a folder or a whole drive without administrator rights: a parallel walk of the folders.
//!
//! The scan only reads. It never follows symbolic links or junctions, so nothing is counted twice and
//! nothing outside the scanned folder is reached. Folders it may not read are counted, not fatal.
//!
//! OneDrive can keep a file only in the cloud and show it here with its full size. Such a file counts
//! as what it takes on this disk; the rest is added up apart, as `in_cloud`.

use crate::categories::{Category, CategoryTotal};
use crate::classify::{Class, classify};
use crate::guess::guess;
use crate::in_use::InUse;
use crate::opened::{History, Opened};
use crate::personal::Personal;
use crate::pick::{Refusal, around, is_untouchable, marked, refusal};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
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
    /// Folders and files that could not be read.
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

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Counts one file of `bytes` found.
    pub(crate) fn add_file(&self, bytes: u64) {
        self.files.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Counts one folder found.
    pub(crate) fn add_folder(&self) {
        self.folders.fetch_add(1, Ordering::Relaxed);
    }

    /// Sets the counters back to zero, for a scan that starts again another way. Keeps a cancel.
    #[cfg(any(windows, test))]
    pub(crate) fn reset_counts(&self) {
        for counter in [&self.files, &self.folders, &self.bytes, &self.skipped] {
            counter.store(0, Ordering::Relaxed);
        }
    }
}

/// One file in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileNode {
    pub name: String,
    /// What it takes on this disk.
    pub bytes: u64,
    /// What of it is only in the cloud (OneDrive); 0 for an ordinary file.
    pub in_cloud: u64,
    /// Last change, in seconds since 1970 (UTC); `None` when Windows does not say.
    pub modified: Option<u64>,
    /// NTFS last access, the same way; trusted only where Windows keeps it (see `opened`).
    pub accessed: Option<u64>,
}

/// One folder in the tree, with everything under it already added up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderNode {
    pub name: String,
    /// All files under this folder, at any depth.
    pub bytes: u64,
    /// What of them is only in the cloud, on top of `bytes`.
    pub in_cloud: u64,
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
    progress.add_folder();
    if progress.is_cancelled() {
        return FolderNode::holding(name, false, Vec::new(), Vec::new());
    }
    let Ok(entries) = fs::read_dir(path) else {
        progress.skipped.fetch_add(1, Ordering::Relaxed);
        return FolderNode::holding(name, true, Vec::new(), Vec::new());
    };
    let mut files = Vec::new();

    let mut subfolders = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let Ok(kind) = entry.file_type() else {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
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
            let (bytes, in_cloud) = split_cloud(meta.len(), cloud::on_disk(&entry, &meta));
            progress.add_file(bytes);
            files.push(FileNode {
                name: entry_name,
                bytes,
                in_cloud,
                modified: meta.modified().ok().and_then(seconds_since_epoch),
                accessed: meta.accessed().ok().and_then(seconds_since_epoch),
            });
        } else {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
        }
    }

    let folders = subfolders
        .into_par_iter()
        .map(|(sub_path, sub_name)| scan_folder(&sub_path, sub_name, progress))
        .collect();
    FolderNode::holding(name, false, files, folders)
}

/// A file's size parted into what is on this disk and what is only in the cloud. `on_disk` is known
/// only for files kept in the cloud; any other is here whole.
pub(crate) fn split_cloud(size: u64, on_disk: Option<u64>) -> (u64, u64) {
    let here = on_disk.map_or(size, |bytes| bytes.min(size));
    (here, size - here)
}

/// Asking Windows how much of a cloud file is on this disk, without downloading it.
#[cfg(windows)]
#[allow(unsafe_code)]
mod cloud {
    use std::fs::{DirEntry, Metadata};
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Foundation::{ERROR_SUCCESS, GetLastError, SetLastError};
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, GetCompressedFileSizeW,
        INVALID_FILE_SIZE,
    };
    use windows_core::HSTRING;

    /// `None` for an ordinary file. Asked only for files Windows marks as not fully here: one more
    /// question for each of a million files would slow the scan down.
    pub(super) fn on_disk(entry: &DirEntry, meta: &Metadata) -> Option<u64> {
        let marks = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0;
        if meta.file_attributes() & marks == 0 {
            return None;
        }
        // The long form, as OneDrive paths easily pass 260 characters. Paths of a scan are whole.
        let path = entry.path();
        let text = path.to_string_lossy();
        let long = if text.starts_with(r"\\") {
            path.as_os_str().to_owned()
        } else {
            format!(r"\\?\{text}").into()
        };
        let mut high = 0u32;
        // SAFETY: the string and the number outlive the call; the error is this thread's own.
        let (low, error) = unsafe {
            SetLastError(ERROR_SUCCESS);
            let low = GetCompressedFileSizeW(&HSTRING::from(long.as_os_str()), Some(&mut high));
            (low, GetLastError())
        };
        // Windows says it is not fully here and cannot say more: take it as not here at all.
        if low == INVALID_FILE_SIZE && error != ERROR_SUCCESS {
            return Some(0);
        }
        Some(u64::from(high) << 32 | u64::from(low))
    }
}

#[cfg(not(windows))]
mod cloud {
    pub(super) fn on_disk(_: &std::fs::DirEntry, _: &std::fs::Metadata) -> Option<u64> {
        None
    }
}

/// What the window shows when a scan is done; the folders themselves come through `list_entries`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanSummary {
    pub root: String,
    pub bytes: u64,
    /// Files kept only in the cloud: they take no space here.
    pub in_cloud: u64,
    pub file_count: u64,
    pub folder_count: u64,
    /// Folders and files that could not be read (usually system folders without administrator rights).
    pub skipped: u64,
    pub elapsed_ms: u64,
    /// How the drive was read.
    pub method: ScanMethod,
    /// What each group (games, video, programs…) takes, biggest first.
    pub categories: Vec<CategoryTotal>,
}

/// How a scan read the drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanMethod {
    /// The drive's table of files, read directly (`fast_scan`, needs administrator rights).
    Fast,
    /// A walk of the folders, one by one.
    Walk,
}

impl ScanSummary {
    pub fn new(
        root: String,
        tree: &FolderNode,
        skipped: u64,
        elapsed_ms: u64,
        method: ScanMethod,
        categories: Vec<CategoryTotal>,
    ) -> Self {
        Self {
            categories,
            method,
            root,
            bytes: tree.bytes,
            in_cloud: tree.in_cloud,
            file_count: tree.file_count,
            folder_count: tree.folder_count,
            skipped,
            elapsed_ms,
        }
    }
}

/// The folder at `path` (folder names from the scanned root down); the root for an empty path.
pub fn find_folder<'a>(tree: &'a FolderNode, path: &[String]) -> Option<&'a FolderNode> {
    path.iter().try_fold(tree, |folder, name| {
        folder.folders.iter().find(|f| &f.name == name)
    })
}

impl FolderNode {
    /// A folder with these contents, their sizes and counts added up.
    pub(crate) fn holding(
        name: String,
        unreadable: bool,
        files: Vec<FileNode>,
        folders: Vec<FolderNode>,
    ) -> Self {
        let mut folder = FolderNode {
            name,
            unreadable,
            bytes: files.iter().map(|f| f.bytes).sum(),
            in_cloud: files.iter().map(|f| f.in_cloud).sum(),
            file_count: files.len() as u64,
            folder_count: 0,
            files,
            folders,
        };
        for sub in &folder.folders {
            folder.bytes += sub.bytes;
            folder.in_cloud += sub.in_cloud;
            folder.file_count += sub.file_count;
            folder.folder_count += 1 + sub.folder_count;
        }
        folder
    }

    /// Takes the thing called `name` out of the folder at `folders` below this one, and its sizes and
    /// counts out of every folder on the way. Returns its bytes; `None` when there is no such thing.
    pub fn remove(&mut self, folders: &[String], name: &str) -> Option<u64> {
        self.take_out(folders, name).map(|gone| gone[0])
    }

    /// The bytes, cloud bytes, files and folders that went.
    fn take_out(&mut self, folders: &[String], name: &str) -> Option<[u64; 4]> {
        let gone = if let Some((next, rest)) = folders.split_first() {
            let sub = self.folders.iter_mut().find(|f| &f.name == next)?;
            sub.take_out(rest, name)?
        } else if let Some(index) = self.folders.iter().position(|f| f.name == name) {
            let sub = self.folders.remove(index);
            [
                sub.bytes,
                sub.in_cloud,
                sub.file_count,
                sub.folder_count + 1,
            ]
        } else {
            let index = self.files.iter().position(|f| f.name == name)?;
            let file = self.files.remove(index);
            [file.bytes, file.in_cloud, 1, 0]
        };
        self.bytes -= gone[0];
        self.in_cloud -= gone[1];
        self.file_count -= gone[2];
        self.folder_count -= gone[3];
        Some(gone)
    }
}

/// One folder or file inside a folder, as the folder view shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub bytes: u64,
    /// What is only in the cloud, on top of `bytes`.
    pub in_cloud: u64,
    pub is_folder: bool,
    /// Files inside, at any depth; 1 for a file.
    pub file_count: u64,
    /// For a file, when it last changed (seconds since 1970, UTC).
    pub modified: Option<u64>,
    /// For a folder that could not be read.
    pub unreadable: bool,
    /// What it is and how safe it is to clean.
    pub class: Class,
    /// When it was last opened, as far as Windows tells, and how that is known.
    pub opened: Option<Opened>,
    /// Why it can't be sent to the Recycle Bin by hand; `None` when it can.
    pub refusal: Option<Refusal>,
}

/// Where a folder of the tree lies, for telling what its entries are and when they were opened.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    /// `C:` for a drive; empty when the scanned folder is not on a lettered drive.
    pub drive: &'a str,
    /// The folder's own names below the drive.
    pub below: &'a [String],
    pub history: &'a History,
    /// The person's own folder, `C:\Users\artur`: only there personal files can be picked.
    pub profile: Option<&'a str>,
    /// The programs and main folders this computer uses, wherever they lie.
    pub in_use: &'a InUse,
    /// The program or code project this folder is part of, from [`crate::pick::around`].
    pub around: Option<Refusal>,
}

impl Place<'_> {
    /// The full Windows path of `name` inside this place, after `more` folders.
    pub(crate) fn full_path(&self, more: &[String], name: &str) -> String {
        let mut path = self.drive.to_owned();
        for part in self
            .below
            .iter()
            .chain(more)
            .map(String::as_str)
            .chain([name])
        {
            path.push('\\');
            path.push_str(part);
        }
        path
    }
}

/// A folder's contents, biggest first, cut to a limit; what is cut is summed up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub bytes: u64,
    pub entries: Vec<Entry>,
    pub hidden_count: u64,
    pub hidden_bytes: u64,
}

/// The folders and files directly inside `folder`, biggest first (ties by name), at most `limit`.
/// `at` says where the folder lies, for telling what each entry is and when it was opened.
pub fn list_entries(folder: &FolderNode, at: &Place, limit: usize) -> Listing {
    enum Item<'a> {
        Folder(&'a FolderNode),
        File(&'a FileNode),
    }
    fn size<'a>(item: &Item<'a>) -> (u64, &'a str) {
        match item {
            Item::Folder(f) => (f.bytes, f.name.as_str()),
            Item::File(f) => (f.bytes, f.name.as_str()),
        }
    }
    let mut items: Vec<Item> = folder
        .folders
        .iter()
        .map(Item::Folder)
        .chain(folder.files.iter().map(Item::File))
        .collect();
    items.sort_by(|a, b| {
        let ((a_bytes, a_name), (b_bytes, b_name)) = (size(a), size(b));
        b_bytes.cmp(&a_bytes).then_with(|| a_name.cmp(b_name))
    });
    let hidden = items.split_off(limit.min(items.len()));
    // Only the entries that are shown are classified: a folder can hold hundreds of thousands.
    let mut path = at.below.to_vec();
    let entries = items
        .into_iter()
        .map(|item| {
            let (name, is_folder) = match &item {
                Item::Folder(f) => (&f.name, true),
                Item::File(f) => (&f.name, false),
            };
            path.push(name.clone());
            let class = classify(&path, is_folder);
            let contents = match item {
                Item::Folder(f) => Some(f),
                Item::File(_) => None,
            };
            let refusal = refusal(at, &path, class, contents);
            let class = guess(marked(class, refusal), &path, contents, Some(folder));
            path.pop();
            let full = at.full_path(&[], name);
            match item {
                Item::Folder(f) => Entry {
                    name: f.name.clone(),
                    bytes: f.bytes,
                    in_cloud: f.in_cloud,
                    is_folder: true,
                    file_count: f.file_count,
                    modified: None,
                    unreadable: f.unreadable,
                    class,
                    opened: at.history.for_folder(&full),
                    refusal,
                },
                Item::File(f) => Entry {
                    name: f.name.clone(),
                    bytes: f.bytes,
                    in_cloud: f.in_cloud,
                    is_folder: false,
                    file_count: 1,
                    modified: f.modified,
                    unreadable: false,
                    class,
                    opened: at.history.for_file(&full, f.accessed),
                    refusal,
                },
            }
        })
        .collect();
    Listing {
        bytes: folder.bytes,
        entries,
        hidden_count: hidden.len() as u64,
        hidden_bytes: hidden.iter().map(|item| size(item).0).sum(),
    }
}

/// One of the biggest files anywhere in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileHit {
    /// Folder names from the scanned root down to the file's folder.
    pub folders: Vec<String>,
    pub name: String,
    pub bytes: u64,
    pub modified: Option<u64>,
    /// What it is and how safe it is to clean.
    pub class: Class,
    /// When it was last opened, as far as Windows tells, and how that is known.
    pub opened: Option<Opened>,
    /// Why it can't be sent to the Recycle Bin by hand; `None` when it can.
    pub refusal: Option<Refusal>,
    /// In a personal folder, so it can't be marked together with others; set by [`note_personal`].
    pub personal: bool,
}

/// Notes which of `files` lie in the person's own folders; `base` says where the tree lies.
pub fn note_personal(files: &mut [FileHit], base: &Place, personal: &Personal) {
    for file in files {
        let path = base.full_path(&file.folders, &file.name);
        file.personal = personal.theme_of(&path, false).is_some();
    }
}

/// Files smaller than this are not worth the person's time until they ask.
pub const WORTH_SHOWING: u64 = 1024 * 1024 * 1024;

/// The biggest files, those the person may clean apart from the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Biggest {
    pub files: Vec<FileHit>,
    /// Not the person's to clean: Windows, programs, games.
    pub untouchable: Vec<FileHit>,
}

/// The biggest files of at least `from` bytes anywhere under `tree`, biggest first, equal sizes by path:
/// up to `limit` in each list. When several files of the same size fall exactly at the limit, which of
/// them make it is not fixed. `base` says where the tree lies, for telling what each file is and when it
/// was opened. With `only`, files of other groups are passed over; with `named`, those without all its
/// words in their name.
pub fn largest_files(
    tree: &FolderNode,
    base: &Place,
    limit: usize,
    only: Option<Category>,
    named: &str,
    from: u64,
) -> Biggest {
    use std::cell::LazyCell;
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    /// Size first, so the heap orders by it; then folders, name and change time.
    type Candidate = (u64, Vec<String>, String, Option<u64>, Option<u64>);
    let words: Vec<String> = named.split_whitespace().map(str::to_lowercase).collect();
    let has_words = |name: &str| {
        let name = name.to_lowercase();
        words.iter().all(|word| name.contains(word))
    };
    /// Whether a file of `bytes` is among the best `limit`; `best` is a min-heap of them, keyed by size.
    fn fits(best: &BinaryHeap<Reverse<Candidate>>, limit: usize, bytes: u64) -> bool {
        best.len() < limit || best.peek().is_some_and(|Reverse((b, ..))| bytes > *b)
    }
    let mut mine: BinaryHeap<Reverse<Candidate>> = BinaryHeap::new();
    let mut untouchable: BinaryHeap<Reverse<Candidate>> = BinaryHeap::new();
    let mut stack: Vec<(&FolderNode, Vec<String>)> = vec![(tree, Vec::new())];
    while let Some((folder, path)) = stack.pop() {
        // Told only for a folder that has a file to judge.
        let at = LazyCell::new(|| Place {
            around: around(tree, &path, base),
            ..*base
        });
        let mut full: Vec<String> = base.below.iter().chain(&path).cloned().collect();
        for file in &folder.files {
            if file.bytes < from
                || !(fits(&mine, limit, file.bytes) || fits(&untouchable, limit, file.bytes))
                || !(words.is_empty() || has_words(&file.name))
            {
                continue;
            }
            full.push(file.name.clone());
            let class = classify(&full, false);
            let wanted = only.is_none_or(|category| Category::of(class.kind) == category);
            let refused = wanted.then(|| refusal(&at, &full, class, None)).flatten();
            let best = if is_untouchable(marked(class, refused), refused) {
                &mut untouchable
            } else {
                &mut mine
            };
            full.pop();
            if wanted && fits(best, limit, file.bytes) {
                best.push(Reverse((
                    file.bytes,
                    path.clone(),
                    file.name.clone(),
                    file.modified,
                    file.accessed,
                )));
                if best.len() > limit {
                    best.pop();
                }
            }
        }
        for sub in folder.folders.iter().filter(|sub| sub.bytes >= from) {
            let mut sub_path = path.clone();
            sub_path.push(sub.name.clone());
            stack.push((sub, sub_path));
        }
    }
    let hits = |best: BinaryHeap<Reverse<Candidate>>| {
        let hit = |Reverse((bytes, folders, name, modified, accessed)): Reverse<Candidate>| {
            let mut path: Vec<String> = base.below.iter().chain(&folders).cloned().collect();
            path.push(name.clone());
            let class = classify(&path, false);
            let at = Place {
                around: around(tree, &folders, base),
                ..*base
            };
            let refusal = refusal(&at, &path, class, None);
            FileHit {
                class: guess(
                    marked(class, refusal),
                    &path,
                    None,
                    find_folder(tree, &folders),
                ),
                refusal,
                personal: false,
                opened: base
                    .history
                    .for_file(&base.full_path(&folders, &name), accessed),
                folders,
                name,
                bytes,
                modified,
            }
        };
        let mut hits: Vec<FileHit> = best.into_iter().map(hit).collect();
        hits.sort_by(|a, b| {
            b.bytes
                .cmp(&a.bytes)
                .then_with(|| a.folders.cmp(&b.folders))
                .then_with(|| a.name.cmp(&b.name))
        });
        hits
    };
    Biggest {
        files: hits(mine),
        untouchable: hits(untouchable),
    }
}

fn seconds_since_epoch(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::classify::Safety;
    use crate::classify::below_drive;

    /// A drive that holds `files` (full paths), each of one byte.
    pub(crate) fn tree_of(files: &[&str]) -> FolderNode {
        let mut tree = empty("");
        for file in files {
            let mut names = below_drive(file);
            let name = names.pop().expect("a name");
            let mut folder = &mut tree;
            for part in names {
                folder.bytes += 1;
                folder.file_count += 1;
                let known = folder.folders.iter().position(|f| f.name == part);
                let index = known.unwrap_or_else(|| {
                    folder.folders.push(empty(&part));
                    folder.folders.len() - 1
                });
                folder = &mut folder.folders[index];
            }
            folder.bytes += 1;
            folder.file_count += 1;
            folder.files.push(FileNode {
                name,
                bytes: 1,
                in_cloud: 0,
                modified: None,
                accessed: None,
            });
        }
        tree
    }

    fn empty(name: &str) -> FolderNode {
        FolderNode {
            name: name.to_owned(),
            bytes: 0,
            in_cloud: 0,
            file_count: 0,
            folder_count: 0,
            unreadable: false,
            files: vec![],
            folders: vec![],
        }
    }

    static NOTHING: std::sync::LazyLock<InUse> = std::sync::LazyLock::new(InUse::default);

    fn nowhere(history: &History) -> Place<'_> {
        Place {
            drive: "",
            below: &[],
            history,
            profile: Some(r"C:\Users\a"),
            in_use: &NOTHING,
            around: None,
        }
    }

    fn inside<'a>(below: &'a [String], history: &'a History) -> Place<'a> {
        Place {
            drive: "C:",
            below,
            history,
            profile: Some(r"C:\Users\a"),
            in_use: &NOTHING,
            around: None,
        }
    }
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
    fn files_are_found_by_words_of_their_name() {
        let tree = tree_of(&[
            r"C:\a\Звіт за Травень.docx",
            r"C:\Звіти\b.docx",
            r"C:\звіт.txt",
        ]);
        let history = History::default();
        let names = |query: &str| -> Vec<String> {
            let found = largest_files(&tree, &inside(&[], &history), 10, None, query, 0);
            found.files.into_iter().map(|hit| hit.name).collect()
        };
        assert_eq!(names("ЗВІТ"), ["звіт.txt", "Звіт за Травень.docx"]);
        assert_eq!(names(" трав  звіт "), ["Звіт за Травень.docx"]);
        assert_eq!(names("немає"), Vec::<String>::new());
        assert_eq!(names(" ").len(), 3);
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
    fn parts_a_cloud_file_into_here_and_there() {
        assert_eq!(split_cloud(100, None), (100, 0));
        assert_eq!(split_cloud(100, Some(0)), (0, 100));
        assert_eq!(split_cloud(100, Some(40)), (40, 60));
        // The disk gives space in whole clusters, so a small file can take more than its size.
        assert_eq!(split_cloud(100, Some(4096)), (100, 0));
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
    fn counters_start_again_but_a_cancel_stays() {
        let progress = ScanProgress::default();
        progress.add_file(10);
        progress.add_folder();
        progress.cancel();
        progress.reset_counts();
        assert_eq!(
            progress.snapshot(),
            ProgressSnapshot {
                files: 0,
                folders: 0,
                bytes: 0,
                skipped: 0
            }
        );
        assert!(progress.is_cancelled());
    }

    #[test]
    fn summary_carries_the_totals() {
        let dir = sample();
        let progress = ScanProgress::default();
        let tree = scan(dir.path(), &progress).expect("scans");
        let summary = ScanSummary::new(
            "X:\\".into(),
            &tree,
            progress.snapshot().skipped,
            42,
            ScanMethod::Walk,
            vec![],
        );
        assert_eq!(
            (summary.bytes, summary.file_count, summary.folder_count),
            (22, 3, 3)
        );
        assert_eq!((summary.skipped, summary.elapsed_ms), (0, 42));
        assert_eq!(
            serde_json::to_value(summary.method).expect("serializes"),
            "walk"
        );
    }

    #[test]
    fn finds_a_folder_by_its_path() {
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(find_folder(&tree, &[]).map(|f| f.bytes), Some(22));
        assert_eq!(
            find_folder(&tree, &path(&["docs", "deep"])).map(|f| f.bytes),
            Some(7)
        );
        assert!(find_folder(&tree, &path(&["docs", "nope"])).is_none());
        assert!(find_folder(&tree, &path(&["a.bin"])).is_none());
    }

    #[test]
    fn takes_a_thing_out_with_its_sizes() {
        let dir = sample();
        let mut tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let docs = ["docs".to_owned()];
        assert_eq!(tree.remove(&docs, "nope"), None);
        assert_eq!(tree.remove(&["nope".to_owned()], "b.txt"), None);
        assert_eq!((tree.bytes, tree.file_count, tree.folder_count), (22, 3, 3));
        assert_eq!(tree.remove(&docs, "b.txt"), Some(5));
        assert_eq!((tree.bytes, tree.file_count, tree.folder_count), (17, 2, 3));
        assert_eq!(tree.remove(&[], "docs"), Some(7));
        assert_eq!((tree.bytes, tree.file_count, tree.folder_count), (10, 1, 1));
        assert!(find_folder(&tree, &docs).is_none());
    }

    #[test]
    fn lists_a_folder_biggest_first_and_sums_what_is_cut() {
        let history = History::default();
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let listing = list_entries(&tree, &nowhere(&history), 2);
        let names: Vec<&str> = listing.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["docs", "a.bin"]);
        assert!(listing.entries[0].is_folder && !listing.entries[1].is_folder);
        assert_eq!(listing.entries[0].file_count, 2);
        assert_eq!(
            (listing.hidden_count, listing.hidden_bytes, listing.bytes),
            (1, 0, 22)
        );
        assert_eq!(list_entries(&tree, &nowhere(&history), 50).hidden_count, 0);
    }

    #[test]
    fn says_what_each_entry_is() {
        let history = History::default();
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let at = vec!["Windows".to_owned()];
        let listing = list_entries(&tree, &inside(&at, &history), 50);
        assert!(
            listing
                .entries
                .iter()
                .all(|e| e.class.safety == Safety::Keep)
        );
        let hits = largest_files(&tree, &inside(&at, &history), 1, None, "", 0).untouchable;
        assert_eq!(hits[0].class.safety, Safety::Keep);
        let loose = list_entries(&tree, &nowhere(&history), 50);
        assert!(
            loose
                .entries
                .iter()
                .all(|e| e.class.safety == Safety::Unknown)
        );
    }

    #[test]
    fn builds_the_full_windows_path() {
        let history = History::default();
        let below = vec!["Users".to_owned(), "a".to_owned()];
        let place = inside(&below, &history);
        assert_eq!(place.full_path(&[], "x.txt"), "C:\\Users\\a\\x.txt");
        assert_eq!(
            place.full_path(&["Docs".to_owned()], "y"),
            "C:\\Users\\a\\Docs\\y"
        );
        assert_eq!(
            inside(&[], &history).full_path(&[], "pagefile.sys"),
            "C:\\pagefile.sys"
        );
    }

    #[test]
    fn finds_the_biggest_files_anywhere() {
        let history = History::default();
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        let hits = largest_files(&tree, &inside(&[], &history), 2, None, "", 0).files;
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].name.as_str(), hits[0].bytes), ("a.bin", 10));
        assert!(hits[0].folders.is_empty());
        assert_eq!((hits[1].name.as_str(), hits[1].bytes), ("c.txt", 7));
        assert_eq!(
            hits[1].folders,
            vec!["docs".to_string(), "deep".to_string()]
        );
        assert_eq!(
            largest_files(&tree, &inside(&[], &history), 10, None, "", 0)
                .files
                .len(),
            3
        );
        assert_eq!(
            largest_files(&tree, &inside(&[], &history), 0, None, "", 0),
            Biggest::default()
        );
    }

    #[test]
    fn finds_the_biggest_files_of_one_group() {
        let history = History::default();
        let dir = sample();
        let tree = scan(dir.path(), &ScanProgress::default()).expect("scans");
        // The bigger `a.bin` is of another group.
        let hits = largest_files(
            &tree,
            &inside(&[], &history),
            1,
            Some(Category::Files),
            "",
            0,
        )
        .files;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "c.txt");
        let none = largest_files(
            &tree,
            &inside(&[], &history),
            5,
            Some(Category::Games),
            "",
            0,
        );
        assert_eq!(none, Biggest::default());
    }

    #[test]
    fn what_is_not_the_persons_to_clean_is_listed_apart() {
        let mut tree = tree_of(&[
            r"C:\pagefile.sys",
            r"C:\Users\a\Videos\film.mp4",
            r"C:\Users\a\Videos\small.mp4",
            r"C:\Users\a\OneDrive\cloud.mp4",
            r"C:\XboxGames\Forza\data.pak",
            r"C:\Tools\Editor\data.bin",
            r"C:\Tools\Editor\editor.exe",
            r"C:\Tools\Editor\unins000.exe",
        ]);
        /// Makes every file but the small one bigger, and the folders with them.
        fn grow(folder: &mut FolderNode) {
            for file in folder.files.iter_mut().filter(|f| f.name != "small.mp4") {
                file.bytes = 5;
            }
            folder.folders.iter_mut().for_each(grow);
            folder.bytes = folder.files.iter().map(|f| f.bytes).sum::<u64>()
                + folder.folders.iter().map(|f| f.bytes).sum::<u64>();
        }
        grow(&mut tree);
        let history = History::default();
        let at = inside(&[], &history);
        let names =
            |files: &[FileHit]| -> Vec<String> { files.iter().map(|f| f.name.clone()).collect() };
        let big = largest_files(&tree, &at, 10, None, "", 5);
        assert_eq!(names(&big.files), ["cloud.mp4", "film.mp4"]);
        assert_eq!(
            names(&big.untouchable),
            [
                "pagefile.sys",
                "data.bin",
                "editor.exe",
                "unins000.exe",
                "data.pak"
            ]
        );
        // Each list has its own limit, so what Windows takes never pushes out the person's files.
        let first = largest_files(&tree, &at, 1, None, "", 5);
        assert_eq!((first.files.len(), first.untouchable.len()), (1, 1));
        assert_eq!(largest_files(&tree, &at, 10, None, "", 0).files.len(), 3);
        assert_eq!(
            largest_files(&tree, &at, 10, None, "", WORTH_SHOWING),
            Biggest::default()
        );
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
