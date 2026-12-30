//! What the person has not touched for long: whole folders where nothing was opened or changed, and
//! single files, biggest first.
//!
//! A folder counts only when every file in it is old, so a living folder with old files is not taken for
//! a forgotten one. Windows, programs, code projects and games are passed over, and so are caches,
//! which have a screen of their own. Nothing here is a suggestion to delete.

use crate::classify::{Kind, classify};
use crate::guess::guess;
use crate::opened::Opened;
use crate::personal::{Personal, Theme};
use crate::pick::{Refusal, part_of, refusal};
use crate::scan::{FileNode, FolderNode, Place};
use serde::Serialize;

/// Smaller things are passed over: there are too many of them and they free next to nothing.
const MIN_BYTES: u64 = 1024 * 1024;
/// How many things the window gets, the biggest.
const SHOWN: usize = 200;
/// For this long after the first sign-in to Windows, files are opened just by being copied and looked over.
const SETTLING: u64 = 30 * 24 * 60 * 60;

/// One thing not touched for long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Old {
    /// Folder names from the scanned root down to the folder it lies in, and its own name.
    pub folders: Vec<String>,
    pub name: String,
    pub is_folder: bool,
    pub bytes: u64,
    pub in_cloud: u64,
    /// Files inside, at any depth; 1 for a file.
    pub file_count: u64,
    /// The last change, and the last opening Windows knows of, of anything in it.
    pub modified: Option<u64>,
    pub opened: Option<Opened>,
    /// What it is, in plain words.
    pub what: &'static str,
    pub personal: Option<Theme>,
    /// Why it can't be sent to the Recycle Bin by hand; `None` when it can.
    pub refusal: Option<Refusal>,
}

/// What was found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    pub things: Vec<Old>,
    pub hidden_count: u64,
    /// Since when Windows here notes the opening of files; `None` when it does not.
    pub known_since: Option<u64>,
}

/// What in `tree` was neither opened nor changed since `before` (seconds since 1970).
///
/// Windows knows nothing of openings before the person began to use it. When `before` is earlier than that, a
/// thing counts if it last changed before `before` and was not opened since Windows settled in.
pub fn find(tree: &FolderNode, base: &Place, personal: &Personal, before: u64) -> Found {
    let known_since = base.history.known_since();
    let mut search = Search {
        base,
        personal,
        changed_before: before,
        opened_before: known_since.map_or(before, |since| before.max(since + SETTLING)),
        found: Vec::new(),
    };
    search.walk(tree, &mut Vec::new());
    let mut things = search.found;
    things.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| (&a.folders, &a.name).cmp(&(&b.folders, &b.name)))
    });
    let hidden_count = things.len().saturating_sub(SHOWN) as u64;
    things.truncate(SHOWN);
    Found {
        things,
        hidden_count,
        known_since,
    }
}

struct Search<'a> {
    base: &'a Place<'a>,
    personal: &'a Personal,
    changed_before: u64,
    opened_before: u64,
    found: Vec<Old>,
}

/// The newest dates of a thing.
#[derive(Clone, Copy, Default)]
struct Dates {
    modified: Option<u64>,
    opened: Option<Opened>,
}

impl Search<'_> {
    fn walk(&mut self, folder: &FolderNode, folders: &mut Vec<String>) {
        for file in folder.files.iter().filter(|f| f.bytes >= MIN_BYTES) {
            if let Some(dates) = self.old_file(file, folders) {
                self.offer(
                    folders,
                    &file.name,
                    None,
                    (file.bytes, file.in_cloud),
                    dates,
                );
            }
        }
        for sub in folder.folders.iter().filter(|f| f.bytes >= MIN_BYTES) {
            if self.is_apart(sub, folders) {
                continue;
            }
            folders.push(sub.name.clone());
            let whole = self.old_folder(sub, folders);
            folders.pop();
            let size = (sub.bytes, sub.in_cloud);
            if !whole.is_some_and(|dates| self.offer(folders, &sub.name, Some(sub), size, dates)) {
                folders.push(sub.name.clone());
                self.walk(sub, folders);
                folders.pop();
            }
        }
    }

    /// Whether nothing in `folder` is the person's to look through.
    fn is_apart(&self, folder: &FolderNode, folders: &[String]) -> bool {
        let below = self.below(folders, &folder.name);
        let class = classify(&below, true);
        let path = self.base.full_path(folders, &folder.name);
        matches!(class.kind, Kind::Cache | Kind::Temp)
            || part_of(None, Some(folder), &path, class, self.base).is_some()
            || matches!(
                refusal(self.base, &below, class, None),
                Some(
                    Refusal::Protected
                        | Refusal::Program
                        | Refusal::Project
                        | Refusal::OtherProfile
                        | Refusal::Game
                )
            )
    }

    /// Adds the thing if the person may have it in the list; `false` when it can't be taken whole.
    fn offer(
        &mut self,
        folders: &[String],
        name: &str,
        folder: Option<&FolderNode>,
        (bytes, in_cloud): (u64, u64),
        dates: Dates,
    ) -> bool {
        let below = self.below(folders, name);
        let class = classify(&below, folder.is_some());
        let refusal = refusal(self.base, &below, class, folder);
        if !matches!(refusal, None | Some(Refusal::Cloud)) {
            return false;
        }
        let path = self.base.full_path(folders, name);
        // OneDrive and what holds the main folders is too wide to be one thing.
        if folder.is_some() && self.base.in_use.holds_main(&path) {
            return false;
        }
        self.found.push(Old {
            folders: folders.to_vec(),
            name: name.to_owned(),
            is_folder: folder.is_some(),
            bytes,
            in_cloud,
            file_count: folder.map_or(1, |f| f.file_count),
            modified: dates.modified,
            opened: dates.opened,
            what: guess(class, &below, folder, None).what,
            personal: self.personal.theme_of(&path, folder.is_some()),
            refusal,
        });
        true
    }

    /// The dates of the file if it is old; one without any date is not.
    fn old_file(&self, file: &FileNode, folders: &[String]) -> Option<Dates> {
        let modified = file.modified.filter(|&at| at < self.changed_before)?;
        let path = self.base.full_path(folders, &file.name);
        let opened = self.base.history.for_file(&path, file.accessed);
        opened
            .is_none_or(|opened| opened.at < self.opened_before)
            .then_some(Dates {
                modified: Some(modified),
                opened,
            })
    }

    /// The newest dates in the folder at `folders` if everything in it is old. A folder that could not
    /// be read whole is not known to be.
    fn old_folder(&self, folder: &FolderNode, folders: &mut Vec<String>) -> Option<Dates> {
        if folder.unreadable {
            return None;
        }
        let mut newest = Dates::default();
        let mut add = |dates: Dates| {
            newest.modified = newest.modified.max(dates.modified);
            let both = [newest.opened, dates.opened].into_iter().flatten();
            newest.opened = both.max_by_key(|o| o.at);
        };
        for file in &folder.files {
            // Windows touches these by itself.
            if !file.name.eq_ignore_ascii_case("desktop.ini") {
                add(self.old_file(file, folders)?);
            }
        }
        for sub in &folder.folders {
            folders.push(sub.name.clone());
            let dates = self.old_folder(sub, folders);
            folders.pop();
            add(dates?);
        }
        Some(newest)
    }

    fn below(&self, folders: &[String], name: &str) -> Vec<String> {
        let up = self.base.below.iter().chain(folders).cloned();
        up.chain([name.to_owned()]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::personal::Choices;
    use crate::scan::tests::tree_of;

    const DAY: u64 = 24 * 60 * 60;
    const NOW: u64 = 1_800_000_000;
    const YEAR: u64 = NOW - 365 * DAY;

    /// A drive of `files`, each 2 MB, with the days since it was changed and, if known, opened.
    fn drive(files: &[(&str, u64, Option<u64>)]) -> FolderNode {
        fn dress(folder: &mut FolderNode, up: &str, files: &[(&str, u64, Option<u64>)]) {
            folder.bytes = folder.file_count * 2 * MIN_BYTES;
            for file in &mut folder.files {
                let path = format!("{up}\\{}", file.name);
                let (_, changed, opened) = files.iter().find(|f| f.0 == path).expect("listed");
                file.bytes = 2 * MIN_BYTES;
                file.modified = Some(NOW - changed * DAY);
                file.accessed = opened.map(|days| NOW - days * DAY);
            }
            for sub in &mut folder.folders {
                let path = format!("{up}\\{}", sub.name);
                dress(sub, &path, files);
            }
        }
        let paths: Vec<&str> = files.iter().map(|f| f.0).collect();
        let mut tree = tree_of(&paths);
        dress(&mut tree, "C:", files);
        tree
    }

    /// The paths found, folders with a trailing `\`.
    fn look(files: &[(&str, u64, Option<u64>)], history: &History, before: u64) -> Vec<String> {
        let tree = drive(files);
        let base = Place {
            drive: "C:",
            below: &[],
            history,
            profile: Some(r"C:\Users\a"),
            in_use: &InUse::default(),
            around: None,
        };
        let personal = Personal::find(&tree, &base, &Choices::default());
        let found = find(&tree, &base, &personal, before);
        let mut paths: Vec<String> = found
            .things
            .iter()
            .map(|t| base.full_path(&t.folders, &t.name) + if t.is_folder { "\\" } else { "" })
            .collect();
        paths.sort();
        paths
    }

    #[test]
    fn a_folder_counts_only_when_all_of_it_is_old() {
        let files = [
            (r"C:\Users\a\Documents\Old\a.docx", 400, None),
            (r"C:\Users\a\Documents\Old\in\b.docx", 500, Some(380)),
            (r"C:\Users\a\Documents\Mixed\old.docx", 400, None),
            (r"C:\Users\a\Documents\Mixed\new.docx", 3, None),
            (r"C:\Users\a\Documents\Read\seen.docx", 900, Some(5)),
        ];
        let expected = [
            r"C:\Users\a\Documents\Mixed\old.docx",
            r"C:\Users\a\Documents\Old\",
        ];
        assert_eq!(
            look(&files, &History::with_access(NOW - 900 * DAY), YEAR),
            expected
        );
    }

    #[test]
    fn programs_projects_and_windows_are_passed_over() {
        let files = [
            (r"C:\Windows\a.log", 900, None),
            (r"C:\Tool\tool.exe", 900, None),
            (r"C:\Tool\tool.dll", 900, None),
            (r"C:\code\.git\HEAD", 900, None),
            (r"C:\code\a.mp4", 900, None),
            (r"C:\Users\b\x.mp4", 900, None),
            (r"C:\Users\a\AppData\Local\App\x.db", 900, None),
            (r"C:\Users\a\AppData\Local\Temp\x.log", 900, None),
            (r"C:\Mixed\tool\t.exe", 900, None),
            (r"C:\Mixed\tool\t.dll", 900, None),
            (r"C:\Mixed\film.mkv", 900, None),
        ];
        let expected = [r"C:\Mixed\film.mkv"];
        assert_eq!(look(&files, &History::default(), YEAR), expected);
    }

    #[test]
    fn a_young_windows_does_not_hide_what_is_old() {
        // Windows is 200 days old: it saw everything copied in then, and one film watched later.
        let windows = History::with_access(NOW - 200 * DAY);
        let files = [
            (r"C:\Films\old.mkv", 700, Some(199)),
            (r"C:\Films\watched.mkv", 700, Some(100)),
            (r"C:\Films\newer.mkv", 300, Some(199)),
        ];
        assert_eq!(look(&files, &windows, YEAR), [r"C:\Films\old.mkv"]);
        // Half a year is less than Windows knows only in part: a hundred days ago is too lately still.
        let half = look(&files, &windows, NOW - 182 * DAY);
        assert_eq!(half, [r"C:\Films\newer.mkv", r"C:\Films\old.mkv"]);
    }
}
