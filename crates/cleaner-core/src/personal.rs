//! The person's own papers, study, lessons, photos: found by where they lie, what is in them and what
//! they are called, and sorted by theme, so they are looked at with care and never offered to clean.
//!
//! Every folder that the person keeps on the desktop counts. One in Documents and the like, or at the top
//! of a drive, counts when it holds documents or photos. The person can add a folder, move
//! one to another theme or say it is not personal; that is kept in a small file and wins over any guess.

use crate::classify::{Kind, below_drive, classify};
use crate::history::add_line;
use crate::opened::Opened;
use crate::pick::{Refusal, around, part_of, refusal};
use crate::scan::{FolderNode, Place, find_folder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::ops::AddAssign;
use std::path::Path;

/// What a personal folder is about. The screen shows them in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Study,
    Tutoring,
    Work,
    Documents,
    Media,
    Other,
}

const THEMES: [Theme; 6] = [
    Theme::Study,
    Theme::Tutoring,
    Theme::Work,
    Theme::Documents,
    Theme::Media,
    Theme::Other,
];

/// Beginnings of words in a folder's name that give its theme away; the first match counts.
const WORDS: &[(Theme, &[&str])] = &[
    (
        Theme::Tutoring,
        &[
            "репетит",
            "учні",
            "учень",
            "учениц",
            "ученик",
            "урок",
            "занятт",
            "заняти",
            "tutor",
            "lesson",
            "pupil",
        ],
    ),
    (
        Theme::Study,
        &[
            "навч",
            "учеб",
            "учёб",
            "школ",
            "шкіл",
            "універ",
            "универ",
            "інститут",
            "аспірант",
            "аспирант",
            "магіст",
            "магист",
            "бакалавр",
            "диплом",
            "курс",
            "лекці",
            "лекци",
            "семестр",
            "реферат",
            "домашк",
            "домашн",
            "завдан",
            "практичн",
            "дисертац",
            "диссертац",
            "конспект",
            "екзам",
            "экзам",
            "іспит",
            "англ",
            "study",
            "school",
            "univer",
            "college",
            "course",
            "lectur",
            "homework",
            "exam",
            "english",
            "thesis",
        ],
    ),
    (
        Theme::Work,
        &[
            "робота",
            "роботи",
            "работа",
            "ворк",
            "проєкт",
            "проект",
            "клієнт",
            "клиент",
            "договор",
            "договір",
            "рахунк",
            "work",
            "job",
            "project",
            "client",
            "contract",
            "invoice",
        ],
    ),
];

/// What the person said about one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Choice {
    path: String,
    /// `None`: not personal.
    theme: Option<Theme>,
}

/// Everything the person said, by lowercase path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices(HashMap<String, Option<Theme>>);

impl Choices {
    /// Reads `file`; nothing chosen when there is none yet. The last word on a folder counts, and lines
    /// that can't be read are passed over.
    pub fn read(file: &Path) -> Choices {
        let text = std::fs::read(file).unwrap_or_default();
        let lines = String::from_utf8_lossy(&text);
        let choices = lines
            .lines()
            .filter_map(|line| serde_json::from_str::<Choice>(line).ok())
            .map(|choice| (choice.path.to_lowercase(), choice.theme));
        Choices(choices.collect())
    }

    /// Adds to `file` what the person said about the folder at `path`.
    pub fn add(file: &Path, path: &str, theme: Option<Theme>) -> io::Result<()> {
        let path = path.to_owned();
        add_line(file, &Choice { path, theme })
    }

    fn of(&self, path: &str) -> Option<Option<Theme>> {
        self.0.get(&path.to_lowercase()).copied()
    }
}

/// How many files of each kind a folder holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub documents: u64,
    pub tables: u64,
    pub slides: u64,
    pub photos: u64,
    pub videos: u64,
}

impl Counts {
    fn papers(&self) -> u64 {
        self.documents + self.tables + self.slides
    }

    fn media(&self) -> u64 {
        self.photos + self.videos
    }

    fn add(&mut self, below: &[String]) {
        let ends = below.last().and_then(|name| name.rsplit_once('.'));
        let end = ends.map(|(_, end)| end.to_lowercase()).unwrap_or_default();
        match end.as_str() {
            "xls" | "xlsx" | "xlsm" | "ods" | "csv" | "gsheet" => self.tables += 1,
            "ppt" | "pptx" | "pps" | "ppsx" | "odp" | "key" | "gslides" => self.slides += 1,
            "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "epub" | "djvu" | "gdoc" => {
                self.documents += 1;
            }
            _ => match classify(below, false).kind {
                Kind::Pictures => self.photos += 1,
                Kind::Video => self.videos += 1,
                _ => {}
            },
        }
    }
}

impl AddAssign for Counts {
    fn add_assign(&mut self, more: Counts) {
        self.documents += more.documents;
        self.tables += more.tables;
        self.slides += more.slides;
        self.photos += more.photos;
        self.videos += more.videos;
    }
}

/// One personal folder, for the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PersonalFolder {
    /// Folder names from the scanned root down to the folder it lies in, and its own name.
    pub folders: Vec<String>,
    pub name: String,
    pub bytes: u64,
    pub in_cloud: u64,
    pub counts: Counts,
    /// Only the files straight in it: the folders inside stand for themselves.
    pub loose: bool,
    pub opened: Option<Opened>,
    /// Why it can't be sent to the Recycle Bin by hand; `None` when it can.
    pub refusal: Option<Refusal>,
}

/// The folders of one theme, biggest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub theme: Theme,
    pub bytes: u64,
    pub in_cloud: u64,
    pub counts: Counts,
    pub folders: Vec<PersonalFolder>,
}

/// The personal folders of one scan.
#[derive(Debug, Default)]
pub struct Personal {
    found: Vec<(Theme, PersonalFolder)>,
    /// The lowercase full path of each, in the same order.
    paths: Vec<String>,
    /// Folders that the person said are not personal.
    not: Vec<String>,
}

impl Personal {
    /// Finds them in `tree`; `base` says where the tree lies.
    pub fn find(tree: &FolderNode, base: &Place, choices: &Choices) -> Personal {
        let mut search = Finder {
            tree,
            base,
            choices,
            found: Personal::default(),
        };
        search.look();
        let mut found = search.found;
        let not = choices.0.iter().filter(|(_, theme)| theme.is_none());
        found.not = not.map(|(path, _)| path.clone()).collect();
        found
    }

    /// By theme, for the window; themes with nothing in them are left out.
    pub fn groups(&self) -> Vec<Group> {
        let of = |theme| {
            let own = self.found.iter().filter(move |(t, _)| *t == theme);
            let mut folders: Vec<PersonalFolder> = own.map(|(_, f)| f.clone()).collect();
            folders.sort_by(|a, b| {
                (b.bytes + b.in_cloud)
                    .cmp(&(a.bytes + a.in_cloud))
                    .then_with(|| a.name.cmp(&b.name))
            });
            let mut counts = Counts::default();
            folders.iter().for_each(|f| counts += f.counts);
            Group {
                theme,
                bytes: folders.iter().map(|f| f.bytes).sum(),
                in_cloud: folders.iter().map(|f| f.in_cloud).sum(),
                counts,
                folders,
            }
        };
        let groups = THEMES.into_iter().map(of);
        groups.filter(|g| !g.folders.is_empty()).collect()
    }

    /// The theme of the thing at `path`: of the personal folder it is or lies in, or else of one that
    /// lies in it and would go with it.
    pub fn theme_of(&self, path: &str, is_folder: bool) -> Option<Theme> {
        let path = path.to_lowercase();
        let inside = |place: &str, path: &str| {
            path.strip_prefix(place)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
        };
        let all = || self.found.iter().zip(&self.paths);
        let its = all()
            .filter(|((_, folder), place)| {
                if folder.loose && !is_folder {
                    path.rsplit_once('\\').is_some_and(|(up, _)| up == *place)
                } else {
                    !folder.loose && inside(place, &path)
                }
            })
            .max_by_key(|(_, place)| place.len());
        if let Some(((theme, _), place)) = its {
            let left_out = |not: &&String| not.len() > place.len() && inside(not, &path);
            return self.not.iter().find(left_out).is_none().then_some(*theme);
        }
        all()
            .find(|(_, place)| inside(&path, place))
            .map(|((theme, _), _)| *theme)
    }
}

/// The theme for the folder at `folders` of `tree` that the person adds by hand. `None` when it can't be
/// personal: it is of Windows, a program or another person, or it holds the whole profile.
pub fn theme_for(tree: &FolderNode, base: &Place, folders: &[String]) -> Option<Theme> {
    let finder = Finder {
        tree,
        base,
        choices: &Choices::default(),
        found: Personal::default(),
    };
    let (name, _) = folders.split_last()?;
    let path = finder.path(folders).to_lowercase();
    let wide = base.profile.is_none_or(|own| {
        let own = own.to_lowercase();
        own == path || own.starts_with(&format!("{path}\\"))
    });
    if wide || !finder.is_own(folders) {
        return None;
    }
    let folder = find_folder(tree, folders)?;
    let counts = finder.measure(folder, folders).counts;
    Some(
        by_name(name)
            .or_else(|| by_names_inside(folder))
            .unwrap_or_else(|| by_contents(counts)),
    )
}

/// How many photos and videos make a folder at the top of a drive personal when no document is in it.
const MANY: u64 = 10;

struct Finder<'a> {
    tree: &'a FolderNode,
    base: &'a Place<'a>,
    choices: &'a Choices,
    found: Personal,
}

impl<'a> Finder<'a> {
    fn look(&mut self) {
        for home in self.homes() {
            if self.choices.of(&home).is_some() {
                continue; // The person spoke of the whole of it.
            }
            let Some((folder, folders)) = self.at(&home) else {
                continue;
            };
            if !self.is_own(&folders) {
                continue;
            }
            self.add_loose(folder, &folders);
            let least = if self.is_desktop(&home) { 0 } else { 1 };
            for sub in &folder.folders {
                self.add_if_personal(sub, &folders, least);
            }
        }
        if let Some(own) = self.base.profile
            && let Some((folder, folders)) = self.at(own)
        {
            for sub in folder.folders.iter().filter(|f| !is_known(&f.name)) {
                self.add_if_personal(sub, &folders, 1);
            }
        }
        if self.base.below.is_empty() {
            let tree = self.tree;
            for sub in tree.folders.iter().filter(|f| !is_known(&f.name)) {
                self.add_if_personal(sub, &[], MANY);
            }
        }
        let choices = self.choices;
        for (path, theme) in &choices.0 {
            if let (Some(theme), Some((folder, folders))) = (theme, self.at(path)) {
                self.push(*theme, folder, &folders, false);
            }
        }
    }

    /// Documents, Desktop and the like, and the top of OneDrive.
    fn homes(&self) -> Vec<String> {
        let mut homes = self.base.in_use.homes();
        if let Some(own) = self.base.profile {
            let usual = ["Desktop", "Documents", "Pictures", "Videos", "Music"];
            homes.extend(usual.map(|name| format!("{own}\\{name}").to_lowercase()));
        }
        homes.sort_unstable();
        homes.dedup();
        homes
    }

    fn is_desktop(&self, path: &str) -> bool {
        let usual = |own: &str| path.eq_ignore_ascii_case(&format!("{own}\\Desktop"));
        self.base.in_use.is_desktop(path) || self.base.profile.is_some_and(usual)
    }

    /// The folder at the full `path`, whatever its case, with the names from the scanned root to it.
    fn at(&self, path: &str) -> Option<(&'a FolderNode, Vec<String>)> {
        if !path.get(..2)?.eq_ignore_ascii_case(self.base.drive) {
            return None;
        }
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let below = below_drive(path);
        let (up, rest) = below.split_at_checked(self.base.below.len())?;
        if !up.iter().zip(self.base.below).all(|(a, b)| same(a, b)) {
            return None;
        }
        let mut folder = self.tree;
        let mut names = Vec::new();
        for name in rest {
            folder = folder.folders.iter().find(|f| same(&f.name, name))?;
            names.push(folder.name.clone());
        }
        Some((folder, names))
    }

    /// Whether the folder may hold the person's things at all: not of a program, a code project or
    /// another person.
    fn is_own(&self, folders: &[String]) -> bool {
        let below: Vec<String> = self.base.below.iter().chain(folders).cloned().collect();
        let refused = refusal(self.base, &below, classify(&below, true), None);
        let own = matches!(
            refused,
            None | Some(Refusal::Cloud | Refusal::MainFolder | Refusal::HoldsProgram)
        );
        own && around(self.tree, folders, self.base).is_none()
    }

    /// The files straight in one of the main folders.
    fn add_loose(&mut self, folder: &FolderNode, folders: &[String]) {
        let mut below: Vec<String> = self.base.below.iter().chain(folders).cloned().collect();
        let mut counts = Counts::default();
        for file in &folder.files {
            below.push(file.name.clone());
            counts.add(&below);
            below.pop();
        }
        if counts.papers() + counts.media() > 0 {
            self.push(by_contents(counts), folder, folders, true);
        }
    }

    /// Adds `sub`, which lies in the folder at `folders`, if its name says what it is or enough of the
    /// person's files are in it.
    fn add_if_personal(&mut self, sub: &FolderNode, folders: &[String], media: u64) {
        let mut folders = folders.to_vec();
        folders.push(sub.name.clone());
        let path = self.path(&folders);
        let home =
            self.base.in_use.holds_main(&path) || self.homes().contains(&path.to_lowercase());
        if home || self.choices.of(&path).is_some() || !self.is_own(&folders) {
            return;
        }
        let counts = self.measure(sub, &folders).counts;
        if sub.file_count == 0 {
            return;
        }
        let named = by_name(&sub.name).or_else(|| by_names_inside(sub));
        let enough = counts.papers() > 0 || counts.media() >= media;
        if let Some(theme) = named.or_else(|| enough.then(|| by_contents(counts))) {
            self.push(theme, sub, &folders, false);
        }
    }

    fn push(&mut self, theme: Theme, folder: &FolderNode, folders: &[String], loose: bool) {
        let Some((name, up)) = folders.split_last() else {
            return;
        };
        let path = self.path(folders);
        let below: Vec<String> = self.base.below.iter().chain(folders).cloned().collect();
        let sum = if loose {
            self.measure_files(folder, folders)
        } else {
            self.measure(folder, folders)
        };
        let at = Place {
            around: around(self.tree, up, self.base),
            ..*self.base
        };
        self.found.found.push((
            theme,
            PersonalFolder {
                folders: up.to_vec(),
                name: name.clone(),
                bytes: sum.bytes,
                in_cloud: sum.in_cloud,
                counts: sum.counts,
                loose,
                opened: self.base.history.for_folder(&path).filter(|_| !loose),
                refusal: refusal(&at, &below, classify(&below, true), Some(folder)),
            },
        ));
        self.found.paths.push(path.to_lowercase());
    }

    fn path(&self, folders: &[String]) -> String {
        let (name, up) = folders.split_last().expect("a folder below the root");
        self.base.full_path(up, name)
    }

    fn measure_files(&self, folder: &FolderNode, folders: &[String]) -> Sum {
        let mut below: Vec<String> = self.base.below.iter().chain(folders).cloned().collect();
        let mut sum = Sum::default();
        for file in &folder.files {
            sum.bytes += file.bytes;
            sum.in_cloud += file.in_cloud;
            below.push(file.name.clone());
            sum.counts.add(&below);
            below.pop();
        }
        sum
    }

    /// What is in `folder`, without the folders that the person spoke of apart.
    fn measure(&self, folder: &FolderNode, folders: &[String]) -> Sum {
        let mut sum = self.measure_files(folder, folders);
        let mut folders = folders.to_vec();
        for sub in &folder.folders {
            folders.push(sub.name.clone());
            let path = self.path(&folders);
            if self.choices.of(&path).is_none() {
                let class = classify(&below_drive(&path), true);
                // The pictures of a program or a code project are no photos of the person.
                if part_of(None, Some(sub), &path, class, self.base).is_some() {
                    sum.bytes += sub.bytes;
                    sum.in_cloud += sub.in_cloud;
                } else {
                    let more = self.measure(sub, &folders);
                    sum.bytes += more.bytes;
                    sum.in_cloud += more.in_cloud;
                    sum.counts += more.counts;
                }
            }
            folders.pop();
        }
        sum
    }
}

#[derive(Default)]
struct Sum {
    bytes: u64,
    in_cloud: u64,
    counts: Counts,
}

/// Folders of a profile or a drive that are gone through apart or hold what programs left there.
fn is_known(name: &str) -> bool {
    let name = name.to_lowercase();
    let known = ["appdata", "downloads", "users", "temp", "tmp"];
    name.starts_with('.') || name.starts_with("onedrive") || known.contains(&name.as_str())
}

fn by_name(name: &str) -> Option<Theme> {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let tells = |starts: &[&str]| {
        words
            .iter()
            .any(|word| starts.iter().any(|start| word.starts_with(start)))
    };
    WORDS
        .iter()
        .find(|(_, starts)| tells(starts))
        .map(|(theme, _)| *theme)
}

/// The theme that the folders straight in `folder` give away, for one whose own name says nothing.
/// Lessons among projects still are lessons, so the order of [`WORDS`] decides.
fn by_names_inside(folder: &FolderNode) -> Option<Theme> {
    let told = |theme| {
        folder
            .folders
            .iter()
            .any(|f| by_name(&f.name) == Some(theme))
    };
    WORDS.iter().map(|(theme, _)| *theme).find(|t| told(*t))
}

fn by_contents(counts: Counts) -> Theme {
    if counts == Counts::default() {
        Theme::Other
    } else if counts.media() > counts.papers() {
        Theme::Media
    } else {
        Theme::Documents
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::tests::tree_of;

    const FILES: &[&str] = &[
        r"C:\Users\a\Documents\Курсова робота\план.docx",
        r"C:\Users\a\Documents\Курсова робота\дані.xlsx",
        r"C:\Users\a\Documents\Учні\оплата.xlsx",
        r"C:\Users\a\Documents\Різне\a.pdf",
        r"C:\Users\a\Documents\Game\save.dat",
        r"C:\Users\a\Documents\site\package.json",
        r"C:\Users\a\Documents\site\a.pdf",
        r"C:\Users\a\Documents\лист.docx",
        r"C:\Users\a\Pictures\Море\1.jpg",
        r"C:\Users\a\Downloads\x\чек.pdf",
        r"C:\Users\a\AppData\Local\App\help.pdf",
        r"C:\Users\b\Documents\Чуже\a.docx",
        r"C:\Мої папери\a.pdf",
        r"C:\Windows\help\a.pdf",
        r"C:\Tool\tool.exe",
        r"C:\Tool\tool.dll",
        r"C:\Tool\manual.pdf",
        r"C:\few\1.jpg",
    ];

    fn found(files: &[&str], in_use: &InUse, choices: &Choices) -> Personal {
        let base = Place {
            drive: "C:",
            below: &[],
            history: &History::default(),
            profile: Some(r"C:\Users\a"),
            in_use,
            around: None,
        };
        Personal::find(&tree_of(files), &base, choices)
    }

    /// Theme and name of each folder found, loose files with a star.
    fn names(personal: &Personal) -> Vec<(Theme, String)> {
        let groups = personal.groups();
        let all = groups
            .iter()
            .flat_map(|g| g.folders.iter().map(|f| (g.theme, f)));
        let mut names: Vec<_> = all
            .map(|(theme, f)| {
                (
                    theme,
                    format!("{}{}", f.name, if f.loose { "*" } else { "" }),
                )
            })
            .collect();
        names.sort_by(|a, b| a.1.cmp(&b.1));
        names
    }

    fn said(words: &[(&str, Option<Theme>)]) -> Choices {
        Choices(words.iter().map(|(p, t)| (p.to_lowercase(), *t)).collect())
    }

    #[test]
    fn finds_the_persons_folders_and_sorts_them_by_theme() {
        let personal = found(FILES, &InUse::default(), &Choices::default());
        let expected = [
            (Theme::Documents, "Documents*"),
            (Theme::Study, "Курсова робота"),
            (Theme::Media, "Море"),
            (Theme::Documents, "Мої папери"),
            (Theme::Documents, "Різне"),
            (Theme::Tutoring, "Учні"),
        ];
        assert_eq!(names(&personal), expected.map(|(t, n)| (t, n.to_owned())));
        let study = &personal.groups()[0];
        assert_eq!((study.counts.documents, study.counts.tables), (1, 1));
        assert_eq!(study.bytes, 2);
    }

    #[test]
    fn main_folders_count_where_they_were_moved() {
        let files = [
            r"C:\Users\a\OneDrive\Стіл\Диплом\a.docx",
            r"C:\Users\a\OneDrive\Інше\b.docx",
        ];
        let mut in_use = InUse::default();
        in_use.add_main(r"C:\Users\a\OneDrive\Стіл");
        in_use.add_cloud(r"C:\Users\a\OneDrive");
        let personal = found(&files, &in_use, &Choices::default());
        let expected = [
            (Theme::Documents, "Інше".to_owned()),
            (Theme::Study, "Диплом".to_owned()),
        ];
        assert_eq!(names(&personal), expected);
        assert_eq!(
            personal.groups()[0].folders[0].refusal,
            Some(Refusal::Cloud)
        );
    }

    #[test]
    fn every_folder_on_the_desktop_is_personal() {
        let files = [
            r"C:\Users\a\OneDrive\Стіл\Різне\Lessons\Марко\a.py",
            r"C:\Users\a\OneDrive\Стіл\Різне\Projects\a.py",
            r"C:\Users\a\OneDrive\Стіл\Масиви\a.py",
            r"C:\Users\a\OneDrive\Стіл\Код\.git\HEAD",
            r"C:\Users\a\Desktop\Щось\a.dat",
        ];
        let mut in_use = InUse::default();
        in_use.set_desktop(r"C:\Users\a\OneDrive\Стіл");
        let personal = found(&files, &in_use, &Choices::default());
        let expected = [
            (Theme::Other, "Масиви"),
            (Theme::Tutoring, "Різне"), // by the folder of lessons in it
            (Theme::Other, "Щось"),
        ];
        assert_eq!(names(&personal), expected.map(|(t, n)| (t, n.to_owned())));
    }

    #[test]
    fn the_persons_word_wins() {
        let choices = said(&[
            (r"C:\Users\a\Documents\Різне", Some(Theme::Tutoring)),
            (r"C:\Users\a\Pictures\Море", None),
            (r"C:\Users\a\Downloads\x", Some(Theme::Documents)),
        ]);
        let personal = found(FILES, &InUse::default(), &choices);
        let names = names(&personal);
        assert!(names.contains(&(Theme::Tutoring, "Різне".into())));
        assert!(names.contains(&(Theme::Documents, "x".into())));
        assert!(!names.iter().any(|(_, name)| name == "Море"));
    }

    #[test]
    fn a_folder_apart_is_not_counted_twice() {
        let files = [
            r"C:\Users\a\Documents\Все\a.pdf",
            r"C:\Users\a\Documents\Все\Учні\b.pdf",
        ];
        let choices = said(&[(r"C:\Users\a\Documents\Все\Учні", Some(Theme::Tutoring))]);
        let personal = found(&files, &InUse::default(), &choices);
        let docs: u64 = personal.groups().iter().map(|g| g.counts.documents).sum();
        assert_eq!(docs, 2);
        assert_eq!(
            personal.theme_of(r"C:\Users\a\Documents\Все\Учні\b.pdf", false),
            Some(Theme::Tutoring)
        );
    }

    #[test]
    fn tells_what_is_personal_around_and_inside() {
        let choices = said(&[(r"C:\Users\a\Documents\Різне\Сміття", None)]);
        let personal = found(FILES, &InUse::default(), &choices);
        for (path, theme) in [
            (
                r"C:\Users\a\Documents\УЧНІ\оплата.xlsx",
                Some(Theme::Tutoring),
            ),
            (r"C:\Users\a\Documents\лист.docx", Some(Theme::Documents)),
            (r"C:\Users\a\Documents\Game", None),
            (r"C:\Users\a\Documents\Різне", Some(Theme::Documents)),
            (r"C:\Users\a\Documents\Різне\Сміття\x", None),
            (r"C:\Users\a\Pictures", Some(Theme::Media)),
            (r"C:\Users\a\Downloads\x", None),
        ] {
            let is_folder = !path.contains(".");
            assert_eq!(personal.theme_of(path, is_folder), theme, "{path}");
        }
    }

    #[test]
    fn only_the_persons_folders_can_be_added() {
        let (in_use, history) = (InUse::default(), History::default());
        let base = Place {
            drive: "C:",
            below: &[],
            history: &history,
            profile: Some(r"C:\Users\a"),
            in_use: &in_use,
            around: None,
        };
        let tree = tree_of(FILES);
        for (path, theme) in [
            (r"C:\Users\a\Downloads\x", Some(Theme::Documents)),
            (r"C:\Users\a\Documents\Game", Some(Theme::Other)),
            (r"C:\few", Some(Theme::Media)),
            (r"C:\Users\a", None),
            (r"C:\Users", None),
            (r"C:\Users\b\Documents", None),
            (r"C:\Users\a\AppData\Local\App", None),
            (r"C:\Windows\help", None),
            (r"C:\Tool", None),
        ] {
            assert_eq!(theme_for(&tree, &base, &below_drive(path)), theme, "{path}");
        }
    }

    #[test]
    fn choices_are_kept_and_the_last_one_counts() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("sub").join("personal.jsonl");
        assert_eq!(Choices::read(&file), Choices::default());
        Choices::add(&file, r"C:\A", Some(Theme::Work)).expect("written");
        Choices::add(&file, r"C:\B", None).expect("written");
        Choices::add(&file, r"C:\a", Some(Theme::Study)).expect("written");
        let expected = said(&[(r"C:\A", Some(Theme::Study)), (r"C:\B", None)]);
        assert_eq!(Choices::read(&file), expected);
    }
}
