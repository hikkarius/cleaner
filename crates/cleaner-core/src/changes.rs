//! What grew and what shrank on a drive since an earlier scan.
//!
//! Each scan leaves the sizes of its big folders in a file on this computer, at most one a day for each
//! drive. A change is told of the folder it happened in: when a game grows, it is the game's folder and
//! not every folder above it.

use crate::classify::{Kind, classify};
use crate::history::add_line;
use crate::scan::{FolderNode, Place, ScanMethod};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::{fs, io};

const MB: u64 = 1024 * 1024;
const HOUR: u64 = 60 * 60;
/// Folders smaller than this are not written down.
const KEPT_BYTES: u64 = 50 * MB;
/// Smaller changes are not worth telling. At least twice [`KEPT_BYTES`], so a folder that only grew past
/// that size is not taken for a new one.
const TOLD_BYTES: u64 = 100 * MB;
/// How many changes the window gets, the biggest.
const SHOWN: usize = 100;
/// How many scans of one drive are kept.
const KEPT_SCANS: usize = 10;
const DAY: u64 = 24 * HOUR;
/// A scan younger than this is too fresh to compare with.
const NEARLY_A_DAY: u64 = 20 * HOUR;
/// The comparison goes this far back, if there is a scan that old.
const A_WEEK: u64 = 7 * DAY + DAY / 2;

/// The big folders of one scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sizes {
    /// What was scanned, `C:\`.
    root: String,
    /// When, in seconds since 1970.
    at: u64,
    /// The two ways of reading a drive see different things, so only like is compared with like.
    method: ScanMethod,
    bytes: u64,
    /// Paths below the root, such as `Users\a\Videos`, and their sizes.
    folders: Vec<(String, u64)>,
}

/// One folder that grew or shrank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// Folder names from the scanned root down to the folder itself; empty for files right in the root.
    pub folders: Vec<String>,
    /// How much it grew; below zero when it shrank.
    pub by: i64,
    /// What it holds now.
    pub bytes: u64,
    /// It is not there any more.
    pub gone: bool,
}

/// Everything that changed since an earlier scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// When the earlier scan was, in seconds since 1970.
    pub since: u64,
    pub by: i64,
    /// Biggest change first.
    pub folders: Vec<Change>,
}

impl Sizes {
    pub fn of(root: &str, at: u64, method: ScanMethod, tree: &FolderNode) -> Sizes {
        let mut folders = Vec::new();
        note(tree, "", &mut folders);
        Sizes {
            root: root.to_owned(),
            at,
            method,
            bytes: tree.bytes,
            folders,
        }
    }

    fn is_like(&self, other: &Sizes) -> bool {
        self.root.eq_ignore_ascii_case(&other.root) && self.method == other.method
    }
}

fn note(folder: &FolderNode, path: &str, into: &mut Vec<(String, u64)>) {
    for sub in folder.folders.iter().filter(|f| f.bytes >= KEPT_BYTES) {
        let path = joined(path, &sub.name);
        into.push((path.clone(), sub.bytes));
        note(sub, &path, into);
    }
}

fn joined(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}\\{name}")
    }
}

/// The scan in `file` to compare `now` with: the oldest one from the last week, or else the newest of
/// those before. `None` when there is none at least a day old.
pub fn earlier(file: &Path, now: &Sizes) -> Option<Sizes> {
    let mut old: Vec<Sizes> = read(file)
        .into_iter()
        .filter(|s| s.is_like(now) && age(s, now) >= NEARLY_A_DAY)
        .collect();
    old.sort_by_key(|s| s.at);
    let in_week = old.iter().position(|s| age(s, now) <= A_WEEK);
    match in_week {
        Some(index) => Some(old.swap_remove(index)),
        None => old.pop(),
    }
}

/// Writes `now` down in `file`, unless there is a scan of that day already. The oldest ones go.
pub fn keep(file: &Path, now: &Sizes) -> io::Result<()> {
    let mut all = read(file);
    let like = |s: &Sizes| s.is_like(now);
    if all.iter().any(|s| like(s) && s.at / DAY == now.at / DAY) {
        return Ok(());
    }
    let mut spare = (all.iter().filter(|s| like(s)).count() + 1).saturating_sub(KEPT_SCANS);
    all.retain(|s| {
        let goes = spare > 0 && like(s);
        spare -= usize::from(goes);
        !goes
    });
    // Written anew beside it first, so a crash never leaves half a file.
    let fresh = file.with_extension("new");
    if fresh.exists() {
        fs::remove_file(&fresh)?;
    }
    for sizes in all.iter().chain([now]) {
        add_line(&fresh, sizes)?;
    }
    fs::rename(fresh, file)
}

/// What changed in `tree` since `old`; `base` says where the tree lies.
pub fn changes(tree: &FolderNode, base: &Place, old: &Sizes) -> Changes {
    let sizes: HashMap<&str, u64> = old.folders.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    let mut inside: HashMap<&str, Vec<&str>> = HashMap::new();
    for (path, _) in &old.folders {
        let up = path.rsplit_once('\\').map_or("", |(up, _)| up);
        inside.entry(up).or_default().push(path);
    }
    let mut look = Look {
        base,
        sizes,
        inside,
        found: Vec::new(),
    };
    look.at(tree, &mut Vec::new(), old.bytes);
    let mut folders = look.found;
    folders.sort_by(|a, b| {
        let size = |c: &Change| std::cmp::Reverse(c.by.unsigned_abs());
        size(a)
            .cmp(&size(b))
            .then_with(|| a.folders.cmp(&b.folders))
    });
    folders.truncate(SHOWN);
    Changes {
        since: old.at,
        by: grown(tree.bytes, old.bytes),
        folders,
    }
}

struct Look<'a> {
    base: &'a Place<'a>,
    /// The earlier sizes by path, and the paths by the folder they lie in.
    sizes: HashMap<&'a str, u64>,
    inside: HashMap<&'a str, Vec<&'a str>>,
    found: Vec<Change>,
}

impl Look<'_> {
    /// Tells of what changed in `folder`, which held `before`: of each big change deeper in it, and of
    /// itself for what is left.
    fn at(&mut self, folder: &FolderNode, path: &mut Vec<String>, before: u64) {
        let mut left = grown(folder.bytes, before);
        if !self.is_one_thing(path) {
            let here = path.join("\\");
            let mut met = HashSet::new();
            for sub in &folder.folders {
                let full = joined(&here, &sub.name);
                let known = self.sizes.get_key_value(full.as_str());
                let was = known.map_or(0, |(_, bytes)| *bytes);
                if let Some((name, _)) = known {
                    met.insert(*name);
                }
                let by = grown(sub.bytes, was);
                if by.unsigned_abs() < TOLD_BYTES {
                    continue;
                }
                left -= by;
                path.push(sub.name.clone());
                if known.is_some() {
                    self.at(sub, path, was);
                } else {
                    self.tell(path, by, sub.bytes, false);
                }
                path.pop();
            }
            let gone = self.inside.get(here.as_str()).cloned().unwrap_or_default();
            for name in gone.into_iter().filter(|name| !met.contains(name)) {
                let was = self.sizes[name];
                if was >= TOLD_BYTES {
                    left += grown(was, 0);
                    let path: Vec<String> = name.split('\\').map(str::to_owned).collect();
                    self.tell(&path, grown(0, was), 0, true);
                }
            }
        }
        if left.unsigned_abs() >= TOLD_BYTES {
            self.tell(path, left, folder.bytes, false);
        }
    }

    /// Windows, one program or one game: what changed inside it says nothing to the person.
    fn is_one_thing(&self, path: &[String]) -> bool {
        let below: Vec<String> = self.base.below.iter().chain(path).cloned().collect();
        let Some(last) = below.last() else {
            return false;
        };
        let is_in = |names: &[&str]| {
            below.len() > 1
                && names
                    .iter()
                    .any(|n| below[below.len() - 2].eq_ignore_ascii_case(n))
        };
        let program = below.len() == 2 && is_in(&["Program Files", "Program Files (x86)"]);
        // Steam lies in `Program Files` with its games in it.
        (program && !last.eq_ignore_ascii_case("Steam") && !last.eq_ignore_ascii_case("Epic Games"))
            || classify(&below, true).kind == Kind::System
            || (is_in(&["common"]) && classify(&below, true).kind == Kind::Games)
    }

    fn tell(&mut self, path: &[String], by: i64, bytes: u64, gone: bool) {
        self.found.push(Change {
            folders: path.to_vec(),
            by,
            bytes,
            gone,
        });
    }
}

fn grown(now: u64, before: u64) -> i64 {
    let by = i64::try_from(now.abs_diff(before)).unwrap_or(i64::MAX);
    if now < before { -by } else { by }
}

fn age(old: &Sizes, now: &Sizes) -> u64 {
    now.at.saturating_sub(old.at)
}

/// The scans in `file`; lines that can't be read are passed over.
fn read(file: &Path) -> Vec<Sizes> {
    String::from_utf8_lossy(&fs::read(file).unwrap_or_default())
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::FileNode;

    fn folder(name: &str, own_mb: u64, folders: Vec<FolderNode>) -> FolderNode {
        FolderNode {
            name: name.to_owned(),
            bytes: own_mb * MB + folders.iter().map(|f| f.bytes).sum::<u64>(),
            in_cloud: 0,
            file_count: 0,
            folder_count: 0,
            unreadable: false,
            files: Vec::<FileNode>::new(),
            folders,
        }
    }

    fn sizes(at: u64, tree: &FolderNode) -> Sizes {
        Sizes::of(r"C:\", at, ScanMethod::Walk, tree)
    }

    fn told(before: &FolderNode, now: &FolderNode) -> (i64, Vec<(String, i64, bool)>) {
        let (history, in_use) = (History::default(), InUse::default());
        let base = Place {
            drive: "C:",
            below: &[],
            history: &history,
            profile: None,
            in_use: &in_use,
            around: None,
        };
        let found = changes(now, &base, &sizes(5, before));
        assert_eq!(found.since, 5);
        let mb = |by: i64| by / 1024 / 1024;
        let folders = found.folders.iter();
        (
            mb(found.by),
            folders
                .map(|c| (c.folders.join("\\"), mb(c.by), c.gone))
                .collect(),
        )
    }

    fn change(path: &str, by: i64) -> (String, i64, bool) {
        (path.to_owned(), by, false)
    }

    #[test]
    fn a_change_is_told_where_it_happened() {
        let drive = |videos, old, new| {
            let mut all = vec![
                folder("Videos", videos, vec![]),
                folder("Small", 30, vec![]),
            ];
            all.extend(old);
            let me = folder("Me", 10, all);
            folder(
                "",
                0,
                vec![folder("Data", 0, vec![me]), folder("New", new, vec![])],
            )
        };
        let before = drive(200, Some(folder("Old", 300, vec![])), 0);
        let now = drive(900, None, 400);
        assert_eq!(
            told(&before, &now),
            (
                800,
                vec![
                    change(r"Data\Me\Videos", 700),
                    change("New", 400),
                    (r"Data\Me\Old".to_owned(), -300, true),
                ]
            )
        );
        assert_eq!(told(&now, &now), (0, vec![]));
    }

    #[test]
    fn many_small_changes_are_told_of_the_folder_above_and_a_game_stays_whole() {
        let drive = |mb| {
            let parts = (0..5).map(|n| folder(&format!("p{n}"), mb, vec![]));
            let game = folder("Game", 0, vec![folder("data", mb * 3, vec![])]);
            let common = folder("common", 0, vec![game]);
            let steam = folder("steamapps", 0, vec![common]);
            folder(
                "",
                0,
                vec![
                    folder("Parts", 0, parts.collect()),
                    folder("Lib", 0, vec![steam]),
                    folder("Windows", 0, vec![folder("System32", mb * 2, vec![])]),
                ],
            )
        };
        assert_eq!(
            told(&drive(60), &drive(120)),
            (
                600,
                vec![
                    change("Parts", 300),
                    change(r"Lib\steamapps\common\Game", 180),
                    change("Windows", 120),
                ]
            )
        );
    }

    #[test]
    fn compares_with_about_a_week_ago_and_keeps_one_scan_a_day() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("made/sizes.jsonl");
        let tree = folder("", 70, vec![folder("a", 60, vec![])]);
        let day = |n: u64| sizes(n * DAY + 9 * HOUR, &tree);
        let since = |now: &Sizes| earlier(&file, now).map(|s| s.at / DAY);
        assert_eq!(since(&day(20)), None);
        keep(&file, &day(1)).expect("keeps");
        // The same day, and only a few hours before.
        assert_eq!(since(&day(1)), None);
        // The only one there is, however old.
        assert_eq!(since(&day(40)), Some(1));
        for n in 2..=20 {
            keep(&file, &day(n)).expect("keeps");
            keep(&file, &sizes(n * DAY + 11 * HOUR, &tree)).expect("keeps");
        }
        assert_eq!(read(&file).len(), KEPT_SCANS);
        assert_eq!(since(&day(20)), Some(13));
        assert_eq!(since(&day(60)), Some(20));
        // Another drive, or the other way of reading this one, is another matter.
        let other = |root, method| Sizes::of(root, 20 * DAY, method, &tree);
        assert_eq!(since(&other(r"D:\", ScanMethod::Walk)), None);
        assert_eq!(since(&other(r"C:\", ScanMethod::Fast)), None);
    }

    #[test]
    fn a_broken_file_only_starts_the_comparison_anew() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("sizes.jsonl");
        fs::write(&file, b"{\"root\":\"C:").expect("writes");
        let now = sizes(DAY, &folder("", 70, vec![]));
        assert_eq!(earlier(&file, &now), None);
        keep(&file, &now).expect("keeps");
        assert_eq!(read(&file), [now]);
    }
}
