//! The few plain groups the overview shows ("games", "video", "programs"…) and how much each takes.

use crate::classify::{Kind, classify};
use crate::scan::FolderNode;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// A group on the overview; every [`Kind`] belongs to exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Games,
    Video,
    Programs,
    Windows,
    /// Photos, documents and music.
    Files,
    /// Archives, disk images and installers.
    Archives,
    /// Caches and temporary files.
    Cache,
    Other,
}

const ALL: [Category; 8] = [
    Category::Games,
    Category::Video,
    Category::Programs,
    Category::Windows,
    Category::Files,
    Category::Archives,
    Category::Cache,
    Category::Other,
];

impl Category {
    pub fn of(kind: Kind) -> Category {
        match kind {
            Kind::Games => Category::Games,
            Kind::Video => Category::Video,
            Kind::Programs => Category::Programs,
            Kind::System => Category::Windows,
            Kind::Pictures | Kind::Documents | Kind::Music => Category::Files,
            Kind::Archives | Kind::Installers => Category::Archives,
            Kind::Cache | Kind::Temp => Category::Cache,
            Kind::Personal | Kind::Other => Category::Other,
        }
    }
}

/// How much one group takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CategoryTotal {
    pub category: Category,
    pub bytes: u64,
    pub files: u64,
}

type Totals = [(u64, u64); ALL.len()];

/// What each group takes under `tree`, a scan of the folder at `below` (names below the drive),
/// biggest first; groups with nothing in them are left out.
pub fn category_totals(tree: &FolderNode, below: &[String]) -> Vec<CategoryTotal> {
    let totals = add_up(tree, below.to_vec());
    let mut found: Vec<CategoryTotal> = ALL
        .iter()
        .zip(totals)
        .filter(|(_, (bytes, _))| *bytes > 0)
        .map(|(&category, (bytes, files))| CategoryTotal {
            category,
            bytes,
            files,
        })
        .collect();
    found.sort_by_key(|total| std::cmp::Reverse(total.bytes));
    found
}

fn add_up(folder: &FolderNode, mut path: Vec<String>) -> Totals {
    let mut totals = folder
        .folders
        .par_iter()
        .map(|sub| {
            let mut sub_path = path.clone();
            sub_path.push(sub.name.clone());
            add_up(sub, sub_path)
        })
        .reduce(Totals::default, |mut sum, part| {
            for (into, from) in sum.iter_mut().zip(part) {
                into.0 += from.0;
                into.1 += from.1;
            }
            sum
        });
    for file in &folder.files {
        path.push(file.name.clone());
        let slot = &mut totals[Category::of(classify(&path, false).kind) as usize];
        slot.0 += file.bytes;
        slot.1 += 1;
        path.pop();
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::FileNode;

    fn folder(name: &str, files: &[(&str, u64)], folders: Vec<FolderNode>) -> FolderNode {
        FolderNode {
            name: name.to_owned(),
            bytes: 0,
            in_cloud: 0,
            file_count: 0,
            folder_count: 0,
            unreadable: false,
            files: files
                .iter()
                .map(|(name, bytes)| FileNode {
                    name: (*name).to_owned(),
                    bytes: *bytes,
                    in_cloud: 0,
                    modified: None,
                    accessed: None,
                })
                .collect(),
            folders,
        }
    }

    #[test]
    fn adds_up_each_group_biggest_first() {
        let tree = folder(
            "C:\\",
            &[("pagefile.sys", 50)],
            vec![
                folder("Windows", &[("notepad.exe", 10)], vec![]),
                folder(
                    "Users",
                    &[],
                    vec![folder(
                        "a",
                        &[],
                        vec![
                            folder("Videos", &[("x.mp4", 100)], vec![]),
                            folder("Documents", &[("a.pdf", 5), ("b.jpg", 6)], vec![]),
                        ],
                    )],
                ),
                folder("Stuff", &[("what.xyz", 1), ("empty.xyz", 0)], vec![]),
            ],
        );
        let totals: Vec<_> = category_totals(&tree, &[])
            .iter()
            .map(|t| (t.category, t.bytes, t.files))
            .collect();
        assert_eq!(
            totals,
            [
                (Category::Video, 100, 1),
                (Category::Windows, 60, 2),
                (Category::Files, 11, 2),
                (Category::Other, 1, 2),
            ]
        );
    }

    #[test]
    fn knows_where_a_scanned_folder_lies() {
        let tree = folder("System32", &[("a.dll", 3)], vec![]);
        let below = ["Windows".to_owned(), "System32".to_owned()];
        assert_eq!(
            category_totals(&tree, &below)[0].category,
            Category::Windows
        );
        assert!(category_totals(&folder("x", &[], vec![]), &[]).is_empty());
    }

    #[test]
    fn each_group_has_its_own_place_in_the_list() {
        for (index, category) in ALL.into_iter().enumerate() {
            assert_eq!(category as usize, index);
        }
    }
}
