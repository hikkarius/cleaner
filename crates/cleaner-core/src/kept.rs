//! The last scan of a drive, kept in a file on this computer, so that opening the program again soon after
//! does not read the whole drive anew.
//!
//! The file holds names, sizes and times. Sums are counted again when it is read, and a file that is
//! damaged, too old or strange in any way is as good as none: the drive is then scanned. Nothing is ever
//! removed on its word alone: each thing is looked at on the disk again first, as after any scan.

use crate::scan::{FileNode, FolderNode, ScanMethod};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

/// Goes up when the layout of the file changes, so an older one is passed over.
const LAYOUT: u32 = 1;
/// A scan older than this is not shown as it is; the drive has lived on since.
const FRESH: u64 = 60 * 60;
/// Folders nested deeper than this are not kept. Windows paths hardly get there.
const DEEPEST: usize = 500;
const HASH: usize = 32;

/// What is known of a scan besides its tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    /// What was scanned, `C:\`.
    pub root: String,
    /// When it began and ended, in seconds since 1970.
    pub began: u64,
    pub ended: u64,
    pub elapsed_ms: u64,
    pub skipped: u64,
    pub method: ScanMethod,
}

#[derive(Serialize, Deserialize)]
struct Head {
    layout: u32,
    about: About,
}

/// Writes the scan to `file`, in place of an earlier one.
pub fn write(file: &Path, about: &About, tree: &FolderNode) -> io::Result<()> {
    let head = Head {
        layout: LAYOUT,
        about: about.clone(),
    };
    let head = serde_json::to_vec(&head).map_err(io::Error::other)?;
    let mut out = Vec::with_capacity(1024 + tree.file_count as usize * 48);
    put_bytes(&mut out, &head);
    put_folder(&mut out, tree, 0)?;
    let hash = blake3::hash(&out);
    out.extend_from_slice(hash.as_bytes());
    // Written beside it first, so a crash never leaves half a file.
    let fresh = file.with_extension("new");
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&fresh, out)?;
    std::fs::rename(fresh, file)
}

/// The scan of `root` in `file`, if it is whole and ended within the last hour before `now`.
pub fn read(file: &Path, root: &str, now: u64) -> Option<(About, FolderNode)> {
    let all = std::fs::read(file).ok()?;
    let (body, hash) = all.split_at_checked(all.len().checked_sub(HASH)?)?;
    let mut rest = Rest(body);
    let head: Head = serde_json::from_slice(rest.bytes()?).ok()?;
    let about = head.about;
    // A clock set back makes the scan seem to come from the future: its age is not known then.
    let fresh = about.ended <= now && now - about.ended <= FRESH;
    if head.layout != LAYOUT || !fresh || !about.root.eq_ignore_ascii_case(root) {
        return None;
    }
    if blake3::hash(body).as_bytes() != hash {
        return None;
    }
    let tree = rest.folder(0)?;
    rest.0.is_empty().then_some((about, tree))
}

fn put_number(out: &mut Vec<u8>, mut number: u64) {
    while number >= 0x80 {
        out.push(number as u8 | 0x80);
        number >>= 7;
    }
    out.push(number as u8);
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put_number(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

/// Zero for an unknown time, so a known one is written one later.
fn put_time(out: &mut Vec<u8>, time: Option<u64>) {
    put_number(out, time.map_or(0, |t| t.saturating_add(1)));
}

fn put_folder(out: &mut Vec<u8>, folder: &FolderNode, depth: usize) -> io::Result<()> {
    if depth > DEEPEST {
        return Err(io::Error::other("nested too deep"));
    }
    put_bytes(out, folder.name.as_bytes());
    out.push(u8::from(folder.unreadable));
    put_number(out, folder.files.len() as u64);
    for file in &folder.files {
        put_bytes(out, file.name.as_bytes());
        put_number(out, file.bytes);
        put_number(out, file.in_cloud);
        put_time(out, file.modified);
        put_time(out, file.accessed);
    }
    put_number(out, folder.folders.len() as u64);
    folder
        .folders
        .iter()
        .try_for_each(|sub| put_folder(out, sub, depth + 1))
}

/// What is not read yet. Every step gives `None` when the file does not hold what it should.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn number(&mut self) -> Option<u64> {
        let mut number = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            number |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(number);
            }
        }
        None
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let length = usize::try_from(self.number()?).ok()?;
        let (bytes, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(bytes)
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    /// The name of one thing: never a way to another place.
    fn name(&mut self) -> Option<String> {
        self.text()
            .filter(|n| !n.is_empty() && n != "." && n != ".." && !n.contains(['\\', '/']))
    }

    fn time(&mut self) -> Option<Option<u64>> {
        self.number().map(|time| time.checked_sub(1))
    }

    fn folder(&mut self, depth: usize) -> Option<FolderNode> {
        if depth > DEEPEST {
            return None;
        }
        // The root is called by its whole path.
        let name = if depth == 0 { self.text() } else { self.name() }?;
        let unreadable = self.byte()? != 0;
        let mut files = Vec::new();
        for _ in 0..self.number()? {
            files.push(FileNode {
                name: self.name()?,
                bytes: self.number()?,
                in_cloud: self.number()?,
                modified: self.time()?,
                accessed: self.time()?,
            });
        }
        let mut folders = Vec::new();
        for _ in 0..self.number()? {
            folders.push(self.folder(depth + 1)?);
        }
        Some(FolderNode::holding(name, unreadable, files, folders))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{ScanProgress, scan};
    use std::fs;

    const NOW: u64 = 1_798_531_200;

    fn about(ended: u64) -> About {
        About {
            root: r"C:\".to_owned(),
            began: ended - 40,
            ended,
            elapsed_ms: 40_000,
            skipped: 3,
            method: ScanMethod::Fast,
        }
    }

    /// A scanned folder with a few things in it, and a place for the file.
    fn sample() -> (tempfile::TempDir, FolderNode, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = dir.path().join("disk");
        fs::create_dir_all(root.join("Відео/deep")).expect("mkdir");
        fs::create_dir(root.join("empty")).expect("mkdir");
        fs::write(root.join("Відео/deep/фільм.mp4"), [1; 300]).expect("write");
        fs::write(root.join("a.txt"), b"abc").expect("write");
        let mut tree = scan(&root, &ScanProgress::default()).expect("scans");
        tree.files[0].modified = None;
        tree.folders[0].unreadable = true;
        let file = dir.path().join("data").join("scan-c.kept");
        (dir, tree, file)
    }

    #[test]
    fn comes_back_as_it_was() {
        let (_dir, tree, file) = sample();
        write(&file, &about(NOW), &tree).expect("writes");
        write(&file, &about(NOW), &tree).expect("writes over the earlier one");
        let (back, same) = read(&file, r"c:\", NOW + 60).expect("reads");
        assert_eq!(back, about(NOW));
        assert_eq!(same, tree);
    }

    #[test]
    fn an_old_one_or_another_drive_is_none() {
        let (_dir, tree, file) = sample();
        assert_eq!(read(&file, r"C:\", NOW), None, "no file yet");
        write(&file, &about(NOW), &tree).expect("writes");
        assert!(read(&file, r"C:\", NOW + FRESH).is_some());
        assert_eq!(read(&file, r"C:\", NOW + FRESH + 1), None);
        assert_eq!(read(&file, r"C:\", NOW - 1), None, "from the future");
        assert_eq!(read(&file, r"D:\", NOW), None);
    }

    #[test]
    fn a_damaged_one_is_none() {
        let (_dir, tree, file) = sample();
        write(&file, &about(NOW), &tree).expect("writes");
        let whole = fs::read(&file).expect("reads");
        for length in 0..whole.len() {
            fs::write(&file, &whole[..length]).expect("writes");
            assert_eq!(read(&file, r"C:\", NOW), None, "cut at {length}");
        }
        for at in 0..whole.len() {
            let mut broken = whole.clone();
            broken[at] ^= 0x20;
            fs::write(&file, broken).expect("writes");
            assert_eq!(read(&file, r"C:\", NOW), None, "changed at {at}");
        }
    }

    #[test]
    fn a_name_that_leads_elsewhere_is_refused() {
        let (_dir, mut tree, file) = sample();
        for name in ["..", r"a\b", "a/b", ""] {
            tree.files[0].name = name.to_owned();
            write(&file, &about(NOW), &tree).expect("writes");
            assert_eq!(read(&file, r"C:\", NOW), None, "{name}");
        }
    }
}
