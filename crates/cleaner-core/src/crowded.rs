//! Folders with thousands of small files. None of them is among the biggest, but together they take
//! space and make copying and backups slow.
//!
//! Each file counts once, for the deepest crowded folder it is in. What the person can do nothing about
//! by hand (Windows, programs and their data, games, a whole profile, code) is passed over; so is the folder
//! for temporary files, which has a screen of its own.

use crate::classify::{Class, Kind, classify};
use crate::pick::{Refusal, marked, part_of, refusal};
use crate::scan::{FolderNode, Place};
use serde::Serialize;

/// A file under this size is small.
const SMALL: u64 = 1024 * 1024;
/// This many small files make a folder crowded.
const CROWD: u64 = 3000;
/// How many folders the window gets, the fullest.
const SHOWN: usize = 100;

/// A crowded folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Crowded {
    /// Folder names from the scanned root down to the folder it lies in, and its own name.
    pub folders: Vec<String>,
    pub name: String,
    /// The small files in it, less those of crowded folders deeper in it.
    pub small_files: u64,
    pub small_bytes: u64,
    /// Everything in it.
    pub bytes: u64,
    /// What it is, in plain words.
    pub what: &'static str,
    /// Why it can't be sent to the Recycle Bin by hand; `None` when it can.
    pub refusal: Option<Refusal>,
}

/// The crowded folders of `tree`, the fullest first; `base` says where the tree lies.
pub fn find(tree: &FolderNode, base: &Place) -> Vec<Crowded> {
    let mut found = Vec::new();
    for sub in &tree.folders {
        look(sub, base, base.around, &mut Vec::new(), &mut found);
    }
    found.sort_by(|a, b| {
        b.small_files
            .cmp(&a.small_files)
            .then_with(|| (&a.folders, &a.name).cmp(&(&b.folders, &b.name)))
    });
    found.truncate(SHOWN);
    found
}

/// Adds what is crowded in `folder`, which lies in `up`, and gives back the count and size of the small
/// files that no crowded folder took. `around` is what `up` is part of.
fn look(
    folder: &FolderNode,
    base: &Place,
    around: Option<Refusal>,
    up: &mut Vec<String>,
    found: &mut Vec<Crowded>,
) -> (u64, u64) {
    if folder.file_count < CROWD {
        return small_in(folder);
    }
    let names = base.below.iter().chain(&*up).cloned();
    let below: Vec<String> = names.chain([folder.name.clone()]).collect();
    let class = classify(&below, true);
    let path = base.full_path(up, &folder.name);
    let part = part_of(around, Some(folder), &path, class, base);
    let at = Place { around, ..*base };
    let refusal = refusal(&at, &below, class, Some(folder));
    // A thing with a wall of its own (a program, a game) is passed over whole; `Users` and `AppData` too are
    // refused, but there is more to see in them.
    let on_the_way = below[0].eq_ignore_ascii_case("Users") && part != Some(Refusal::Program);
    let hopeless = matches!(
        refusal,
        Some(Refusal::Protected | Refusal::Program | Refusal::Game | Refusal::OtherProfile)
    );
    if hopeless && !on_the_way {
        return (0, 0);
    }
    let files = folder.files.iter().filter(|f| f.bytes < SMALL);
    let (mut count, mut bytes) = files.fold((0, 0), |(n, sum), f| (n + 1, sum + f.bytes));
    // A cache or the libraries of a project go whole, so they are told of whole.
    if made_whole(class) {
        (count, bytes) = small_in(folder);
    } else {
        up.push(folder.name.clone());
        for sub in &folder.folders {
            let (more, size) = look(sub, base, part, up, found);
            count += more;
            bytes += size;
        }
        up.pop();
    }
    // The whole profile tells nothing, and what holds a program or code is not to be cleaned as a crowd.
    // `Pictures` stays: its loose files are the person's to look at.
    let is_profile = base
        .profile
        .is_some_and(|own| own.eq_ignore_ascii_case(&path));
    if hopeless || is_profile || matches!(refusal, Some(Refusal::HoldsProgram | Refusal::Project)) {
        return (0, 0);
    }
    if count < CROWD {
        return (count, bytes);
    }
    found.push(Crowded {
        folders: up.clone(),
        name: folder.name.clone(),
        small_files: count,
        small_bytes: bytes,
        bytes: folder.bytes,
        what: marked(class, refusal).what,
        refusal,
    });
    (0, 0)
}

fn made_whole(class: Class) -> bool {
    matches!(class.kind, Kind::Cache | Kind::Temp)
}

fn small_in(folder: &FolderNode) -> (u64, u64) {
    let own = folder.files.iter().filter(|f| f.bytes < SMALL);
    let own = own.fold((0, 0), |(n, sum), f| (n + 1, sum + f.bytes));
    folder
        .folders
        .iter()
        .map(small_in)
        .fold(own, |a, b| (a.0 + b.0, a.1 + b.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::tests::tree_of;

    #[test]
    fn each_small_file_counts_once_for_its_deepest_crowded_folder() {
        let many = |folder: &str, count: u64| {
            (0..count)
                .map(|n| format!(r"C:\{folder}\{n}.txt"))
                .collect::<Vec<_>>()
        };
        let mut paths = many(r"Users\a\Pictures\icons", CROWD);
        paths.extend(many(r"Users\a\Pictures\more", CROWD / 2));
        paths.extend(many(r"Users\a\Pictures\rest", CROWD / 2 + 1));
        paths.extend(many(r"Users\a\web\node_modules\x", CROWD));
        paths.extend(many(r"Users\a\AppData\Local\App", CROWD));
        paths.extend(many(r"Users\a\AppData\Local\Temp\x", CROWD + 5));
        paths.extend(many(r"Users\b\Pictures", CROWD));
        paths.extend(many(r"Windows\System32", CROWD));
        paths.extend(many("few", CROWD - 1));
        // Too wide to be told of: the profile and what holds a program.
        paths.extend(many(r"Users\a\one", CROWD / 2));
        paths.extend(many(r"Users\a\two", CROWD / 2));
        paths.extend(many(r"Users\a\tool\data", CROWD));
        paths.extend([r"C:\Users\a\tool\t.exe", r"C:\Users\a\tool\t.dll"].map(str::to_owned));
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let mut tree = tree_of(&paths);
        fn big(folder: &mut FolderNode) {
            if folder.name == "icons" {
                folder.files[0].bytes = SMALL;
            }
            folder.folders.iter_mut().for_each(big);
        }
        let (history, in_use) = (History::default(), InUse::default());
        let base = Place {
            drive: "C:",
            below: &[],
            history: &history,
            profile: Some(r"C:\Users\a"),
            in_use: &in_use,
            around: None,
        };
        let told = |tree: &FolderNode| -> Vec<(String, u64)> {
            let found = find(tree, &base);
            let path = |c: &Crowded| {
                c.folders
                    .iter()
                    .skip(2)
                    .chain([&c.name])
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\\")
            };
            found.iter().map(|c| (path(c), c.small_files)).collect()
        };
        let expected = |icons: &[(&str, u64)]| -> Vec<(String, u64)> {
            icons.iter().map(|(p, n)| ((*p).to_owned(), *n)).collect()
        };
        assert_eq!(
            told(&tree),
            expected(&[
                ("Pictures", CROWD + 1),
                (r"Pictures\icons", CROWD),
                (r"web\node_modules", CROWD),
            ])
        );
        // One of the icons is big, so they are no crowd by themselves.
        big(&mut tree);
        assert_eq!(told(&tree)[0], ("Pictures".to_owned(), 2 * CROWD));
    }
}
