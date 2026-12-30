//! One thing the person picks by hand on the map or in a list, to send to the Recycle Bin.
//!
//! Wider than [`crate::clean`], which only offers what programs make again: here the person may also
//! part with their own files. So the walls differ: Windows, programs and their data wherever they
//! lie, code projects, whole main folders, other people's profiles, OneDrive and games of a launcher
//! can never be picked, and the window says why. What passes is checked once more on the disk, just
//! before it goes.

use crate::classify::{Class, Kind, Safety, classify};
use crate::clean::{Checks, Left, Outcome, Why, is_protected, own_place, still_there};
use crate::history::Gone;
use crate::scan::{FolderNode, Place};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Why a thing can never be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Windows, or programs and their data in their usual places.
    Protected,
    /// Part of a program that lies somewhere else.
    Program,
    /// Part of a code project: what is in it may be needed to run.
    Project,
    /// A program or a code project lies somewhere in it.
    HoldsProgram,
    /// A drive, a profile or one of its main folders: only things inside may go.
    MainFolder,
    /// Someone else's profile, or the person's own is not known.
    OtherProfile,
    /// Deleting it here would delete it from the cloud too.
    Cloud,
    /// Its launcher must remove it.
    Game,
}

/// Folders at the top of a drive where launchers put their games.
const LAUNCHERS: &[&str] = &["XboxGames", "Riot Games", "Epic Games", "GOG Games"];

/// Folders that Windows makes at the top of any drive, besides those `classify` knows.
const OF_WINDOWS: &[&str] = &[
    "Windows",
    "Windows.old",
    "WindowsApps",
    "WpSystem",
    "WUDownloadCache",
    "MSOCache",
    "PerfLogs",
    "inetpub",
];

/// Why the thing at `below` (names below the drive of `at`) can't be picked; `None` when it can.
/// `class` is what it is, `folder` its contents when it is a folder, and `at` the folder it lies in.
pub fn refusal(
    at: &Place,
    below: &[String],
    class: Class,
    folder: Option<&FolderNode>,
) -> Option<Refusal> {
    let path = full(at.drive, below);
    walls(at, below, &path, class).or_else(|| {
        if at.in_use.touches_cloud(&path) {
            return Some(Refusal::Cloud);
        }
        if at.in_use.holds_main(&path) {
            return Some(Refusal::MainFolder);
        }
        if let Some(part) = part_of(at.around, folder, &path, class, at) {
            return Some(part);
        }
        // A cache is made again whole, whatever programs came with it.
        let folder = folder.filter(|_| !is_made_again(class))?;
        if at.in_use.holds_program(&path) {
            return Some(Refusal::HoldsProgram);
        }
        holds(folder, &mut below.to_vec(), at)
    })
}

/// The mark a thing shows on its row: what belongs to a program or a code project says so, whatever its
/// extension is.
pub(crate) fn marked(class: Class, refusal: Option<Refusal>) -> Class {
    let own = matches!(
        class.kind,
        Kind::Video | Kind::Music | Kind::Pictures | Kind::Documents
    );
    let what = match refusal {
        // A film among a program's files may well be the person's: telling them to uninstall is wrong.
        Some(Refusal::Program | Refusal::Project) if own => {
            return Class {
                safety: Safety::Review,
                what: "Лежить у папці програми чи проєкту. Якщо це твоє й зайве, видали його там або через Провідник.",
                ..class
            };
        }
        Some(Refusal::Program) => {
            "Частина програми на цьому комп'ютері. Видаляй її через Параметри → Програми."
        }
        Some(Refusal::Project) => "Частина проєкту з кодом. Без неї він може не запуститися.",
        _ => return class,
    };
    Class {
        safety: Safety::Keep,
        what,
        ..class
    }
}

/// Whether a thing with this mark and refusal is not the person's to clean at all, so the lists hide it
/// until asked: Windows, programs and their data, games, other people's files.
pub(crate) fn is_untouchable(class: Class, refusal: Option<Refusal>) -> bool {
    match refusal {
        None | Some(Refusal::Cloud) => false,
        Some(Refusal::Program | Refusal::Project) => class.safety == Safety::Keep,
        Some(_) => true,
    }
}

/// The walls that the place alone decides.
fn walls(at: &Place, below: &[String], path: &str, class: Class) -> Option<Refusal> {
    let is = |index: usize, name: &str| {
        below
            .get(index)
            .is_some_and(|p| p.eq_ignore_ascii_case(name))
    };
    let Some(top) = below.first() else {
        return Some(Refusal::MainFolder);
    };
    if at.drive.is_empty() {
        return Some(Refusal::Protected);
    }
    let in_users = is(0, "Users");
    if in_users {
        if below.len() == 1 {
            return Some(Refusal::MainFolder);
        }
        if !own_place(at.drive, below, at.profile) {
            return Some(Refusal::OtherProfile);
        }
        if below.len() == 2 {
            return Some(Refusal::MainFolder);
        }
        if below[2].to_lowercase().starts_with("onedrive") {
            return Some(Refusal::Cloud);
        }
    }
    let of_launcher = LAUNCHERS.iter().any(|name| top.eq_ignore_ascii_case(name));
    if class.kind == Kind::Games || of_launcher {
        return Some(Refusal::Game);
    }
    // Names Windows keeps for itself start with `$`; what an update left behind, only Windows removes.
    let of_windows = top.starts_with('$') || OF_WINDOWS.iter().any(|name| is(0, name));
    if class.safety == Safety::Keep || class.kind == Kind::System || of_windows {
        return Some(Refusal::Protected);
    }
    // A program's own folder at the top of a drive is named like one in a profile.
    if !in_users {
        if top.starts_with('.') {
            return Some(Refusal::Protected);
        }
        return is_protected(path).then_some(Refusal::Protected);
    }
    // Settings of programs live in `AppData` and in folders such as `.ssh`.
    if below[2].starts_with('.') || (is(2, "AppData") && is_protected(path)) {
        return Some(Refusal::Protected);
    }
    (below.len() == 3).then_some(Refusal::MainFolder)
}

fn is_made_again(class: Class) -> bool {
    matches!(class.kind, Kind::Cache | Kind::Temp)
}

/// Which program or code project the thing at `path` is part of: `around` is what the folder it lies
/// in is part of, `folder` its own contents when it is a folder. A program wins over a project.
pub(crate) fn part_of(
    around: Option<Refusal>,
    folder: Option<&FolderNode>,
    path: &str,
    class: Class,
    at: &Place,
) -> Option<Refusal> {
    if around == Some(Refusal::Program) || at.in_use.is_program(path) {
        return Some(Refusal::Program);
    }
    // `node_modules` of a project is downloaded again; the programs in it are not the person's.
    if is_made_again(class) {
        return None;
    }
    // Some people keep their whole profile in Git, or a stray `package.json` on the desktop: that makes
    // no project of everything there.
    let up = path.rsplit_once('\\').map_or("", |(up, _)| up);
    let own_folder = at
        .profile
        .is_some_and(|own| own.eq_ignore_ascii_case(path) || own.eq_ignore_ascii_case(up));
    match folder {
        Some(folder) if looks_like_program(folder) && !is_downloaded(path, at) => {
            Some(Refusal::Program)
        }
        Some(folder) if !own_folder && is_code_project(folder) => Some(Refusal::Project),
        _ => around,
    }
}

/// What the folder at `folders` of `tree` is part of; `base` says where the tree lies.
pub fn around(tree: &FolderNode, folders: &[String], base: &Place) -> Option<Refusal> {
    let mut below = base.below.to_vec();
    let mut folder = tree;
    let mut part = None;
    for name in folders {
        folder = folder.folders.iter().find(|f| f.name == *name)?;
        below.push(name.clone());
        let (path, class) = (full(base.drive, &below), classify(&below, true));
        part = part_of(part, Some(folder), &path, class, base);
    }
    part
}

/// What lies deeper in `folder`, at `below`, that must not go with it.
fn holds(folder: &FolderNode, below: &mut Vec<String>, at: &Place) -> Option<Refusal> {
    folder.folders.iter().find_map(|sub| {
        if sub.name.eq_ignore_ascii_case("steamapps") {
            return Some(Refusal::Game);
        }
        below.push(sub.name.clone());
        let class = classify(below, true);
        let found = if is_made_again(class) {
            None
        } else if part_of(None, Some(sub), &full(at.drive, below), class, at).is_some() {
            Some(Refusal::HoldsProgram)
        } else {
            holds(sub, below, at)
        };
        below.pop();
        found
    })
}

/// Whether the files straight in `folder` are those of a program: one to start, with its libraries or
/// its own remover next to it.
pub(crate) fn looks_like_program(folder: &FolderNode) -> bool {
    let ends = |name: &str, end: &str| {
        name.len() > end.len()
            && name
                .get(name.len() - end.len()..)
                .is_some_and(|tail| tail.eq_ignore_ascii_case(end))
    };
    let (mut starts, mut helped) = (false, false);
    for file in &folder.files {
        if ends(&file.name, ".exe") {
            starts = true;
            helped |= file
                .name
                .get(..5)
                .is_some_and(|head| head.eq_ignore_ascii_case("unins"));
        }
        helped |= ends(&file.name, ".dll") || ends(&file.name, ".sys");
        if starts && helped {
            return true;
        }
    }
    false
}

/// What only the top folder of a code project has, besides solutions and projects of Visual Studio.
const OF_PROJECTS: &[&str] = &[
    ".git", // a folder in a clone, a file in a second working copy
    ".venv",
    "venv",
    "node_modules",
    "package.json",
    "requirements.txt",
    "pyproject.toml",
    "Cargo.toml",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "composer.json",
    "docker-compose.yml",
    "Dockerfile",
];

/// Whether the folder is the top of a code project. One without Git counts too: it has no other copy.
fn is_code_project(folder: &FolderNode) -> bool {
    let marks = |name: &str| OF_PROJECTS.iter().any(|m| name.eq_ignore_ascii_case(m));
    folder.folders.iter().any(|f| marks(&f.name))
        || folder.files.iter().any(|f| {
            let end = f.name.rsplit_once('.').map_or("", |(_, end)| end);
            marks(&f.name)
                || ["sln", "csproj"]
                    .iter()
                    .any(|e| end.eq_ignore_ascii_case(e))
        })
}

/// Whether `path` is in the person's Downloads: an unpacked program there is mostly a leftover, so
/// only one that Windows knows (`InUse`) counts.
fn is_downloaded(path: &str, at: &Place) -> bool {
    at.profile.is_some_and(|own| {
        let downloads = format!("{}\\downloads\\", own.to_lowercase());
        path.to_lowercase().starts_with(&downloads)
    })
}

/// A thing of the last scan, picked by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    /// The full Windows path, `D:\Films\old.mkv`.
    pub path: String,
    pub is_folder: bool,
    pub bytes: u64,
}

/// Sends `picked` to the Recycle Bin through `send` ([`crate::clean::to_recycle_bin`] on Windows)
/// after one more look at the disk: it must still be what the scan saw, with no links on the way or
/// inside, and nothing in it changed since `scanned_at` (seconds since 1970, when the scan began).
/// The caller has asked [`refusal`] first.
pub fn recycle_picked(
    picked: &Picked,
    scanned_at: u64,
    checks: &Checks,
    send: impl FnOnce(&Path) -> Result<(), Why>,
) -> Result<(), Why> {
    recycle_at(
        picked,
        scanned_at,
        checks,
        &|path| PathBuf::from(path),
        send,
    )
}

/// Sends several `picked` things to the Recycle Bin, one at a time, each as [`recycle_picked`] does.
/// `allowed` answers for each just before it goes whether the rules let it. `go_on` hears before each
/// one how many are done, and stops by saying `false`; what is in the Recycle Bin stays there.
pub fn recycle_several(
    picked: &[Picked],
    scanned_at: u64,
    checks: &Checks,
    allowed: impl Fn(usize) -> Result<(), Why>,
    send: impl FnMut(&Path) -> Result<(), Why>,
    go_on: impl FnMut(usize) -> bool,
) -> Outcome {
    let place = |path: &str| PathBuf::from(path);
    several_at(picked, scanned_at, checks, &place, allowed, send, go_on)
}

/// [`recycle_several`], with `place` as in [`recycle_at`].
fn several_at(
    picked: &[Picked],
    scanned_at: u64,
    checks: &Checks,
    place: &dyn Fn(&str) -> PathBuf,
    allowed: impl Fn(usize) -> Result<(), Why>,
    mut send: impl FnMut(&Path) -> Result<(), Why>,
    mut go_on: impl FnMut(usize) -> bool,
) -> Outcome {
    let mut outcome = Outcome::default();
    for (index, thing) in picked.iter().enumerate() {
        if !go_on(index) {
            outcome.not_reached = (picked.len() - index) as u64;
            break;
        }
        let (path, bytes) = (thing.path.clone(), thing.bytes);
        let went =
            allowed(index).and_then(|()| recycle_at(thing, scanned_at, checks, place, &mut send));
        match went {
            Ok(()) => {
                outcome.recycled += 1;
                outcome.recycled_bytes += bytes;
                outcome.gone.push(Gone { path, bytes });
            }
            Err(why) => outcome.left.push(Left {
                path,
                group: None,
                bytes,
                why,
            }),
        }
    }
    outcome
}

/// [`recycle_picked`], with `place` turning a Windows path into its place on this disk, for tests.
fn recycle_at(
    picked: &Picked,
    scanned_at: u64,
    checks: &Checks,
    place: &dyn Fn(&str) -> PathBuf,
    send: impl FnOnce(&Path) -> Result<(), Why>,
) -> Result<(), Why> {
    let newest = still_there(&picked.path, picked.is_folder, checks, place)?;
    if newest > scanned_at {
        return Err(Why::Changed);
    }
    send(&place(&picked.path))
}

/// Shows the thing at `path` in Windows Explorer, picked in its folder. `false` when Windows could not
/// start Explorer.
#[cfg(windows)]
pub fn reveal(path: &str) -> bool {
    explorer(&format!("/select,\"{path}\""))
}

/// Opens the folder or the file at `path` as a double click in Windows Explorer would. `false` when it is
/// no more there or Windows could not start Explorer. The caller has made sure that a file is
/// [`crate::classify::is_for_looking`]. Explorer passes the file on to the person's own, so the program that
/// shows it gets no administrator rights from this one.
#[cfg(windows)]
pub fn open_there(path: &str) -> bool {
    if !Path::new(path).exists() {
        return false;
    }
    explorer(&format!("\"{path}\""))
}

#[cfg(windows)]
pub(crate) fn explorer(arguments: &str) -> bool {
    use std::os::windows::process::CommandExt;
    // The whole path, so no other `explorer.exe` can be taken for it. A quote cannot be in a name.
    let Some(windows) = std::env::var_os("SystemRoot") else {
        return false;
    };
    std::process::Command::new(Path::new(&windows).join("explorer.exe"))
        .raw_arg(arguments)
        .spawn()
        .is_ok()
}

fn full(drive: &str, below: &[String]) -> String {
    format!("{drive}\\{}", below.join("\\"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::{below_drive, drive_of};
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::tests::tree_of;

    const ME: Option<&str> = Some(r"C:\Users\a");

    fn ask_as(path: &str, is_folder: bool, profile: Option<&str>) -> Option<Refusal> {
        let below = below_drive(path);
        let at = Place {
            drive: &drive_of(path),
            below: &[],
            history: &History::default(),
            profile,
            in_use: &InUse::default(),
            around: None,
        };
        refusal(&at, &below, classify(&below, is_folder), None)
    }

    fn ask(path: &str, is_folder: bool) -> Option<Refusal> {
        ask_as(path, is_folder, ME)
    }

    /// The answer for the thing at `path` in a drive that holds `files` (full paths).
    fn ask_in(files: &[&str], in_use: &InUse, path: &str) -> Option<Refusal> {
        let tree = tree_of(files);
        let below = below_drive(path);
        let (name, folders) = below.split_last().expect("a name");
        let mut at = Place {
            drive: &path[..2],
            below: &[],
            history: &History::default(),
            profile: ME,
            in_use,
            around: None,
        };
        at.around = around(&tree, folders, &at);
        let mut parent = &tree;
        for part in folders {
            let next = parent.folders.iter().find(|f| f.name == *part);
            parent = next.expect("a folder");
        }
        let folder = parent.folders.iter().find(|f| f.name == *name);
        refusal(&at, &below, classify(&below, folder.is_some()), folder)
    }

    #[test]
    fn a_program_anywhere_stays_whole() {
        use Refusal::*;
        let files = [
            r"D:\Tools\App\app.exe",
            r"D:\Tools\App\core.dll",
            r"D:\Tools\App\media\intro.mp4",
            r"D:\Tools\notes.txt",
            r"D:\Films\a.mkv",
            r"D:\Old\setup.exe",
            r"D:\Lib\only.dll",
            r"D:\Ed\Ed.EXE",
            r"D:\Ed\unins000.exe",
        ];
        let none = InUse::default();
        for (path, answer) in [
            (r"D:\Tools\App", Some(Program)),
            (r"D:\Tools\App\core.dll", Some(Program)),
            (r"D:\Tools\App\media", Some(Program)),
            (r"D:\Tools\App\media\intro.mp4", Some(Program)),
            (r"D:\Tools", Some(HoldsProgram)),
            (r"D:\Ed", Some(Program)),
            (r"D:\Tools\notes.txt", None),
            (r"D:\Films", None),
            (r"D:\Films\a.mkv", None),
            (r"D:\Old", None),
        ] {
            assert_eq!(ask_in(&files, &none, path), answer, "{path}");
        }
    }

    #[test]
    fn what_windows_knows_stays() {
        use Refusal::*;
        let files = [
            r"D:\py\python\lib\os.py",
            r"D:\py\my.txt",
            r"D:\Mine\Documents\a.docx",
            r"D:\Cloud\b.docx",
            r"C:\Users\a\Downloads\tool.exe",
            r"C:\Users\a\Downloads\app\app.exe",
            r"C:\Users\a\Downloads\app\app.dll",
        ];
        let mut in_use = InUse::default();
        in_use.add_folder(r"D:\py\python");
        in_use.add_program(r"C:\Users\a\Downloads\tool.exe");
        in_use.add_main(r"D:\Mine\Documents");
        in_use.add_cloud(r"D:\Cloud");
        for (path, answer) in [
            (r"D:\py\python\lib\os.py", Some(Program)),
            (r"D:\py", Some(HoldsProgram)),
            (r"D:\py\my.txt", None),
            (r"D:\Mine", Some(MainFolder)),
            (r"D:\Mine\Documents", Some(MainFolder)),
            (r"D:\Mine\Documents\a.docx", None),
            (r"D:\Cloud", Some(Cloud)),
            (r"D:\Cloud\b.docx", Some(Cloud)),
            (r"C:\Users\a\Downloads\tool.exe", Some(Program)),
            // Unpacked in Downloads, and Windows does not know it: a leftover.
            (r"C:\Users\a\Downloads\app", None),
        ] {
            assert_eq!(ask_in(&files, &in_use, path), answer, "{path}");
        }
        // The same folder once a shortcut leads to it.
        in_use.add_program(r"C:\Users\a\Downloads\app\app.exe");
        let app = r"C:\Users\a\Downloads\app";
        assert_eq!(ask_in(&files, &in_use, app), Some(Program));
    }

    #[test]
    fn a_code_project_stays_but_its_downloads_may_go() {
        use Refusal::*;
        let files = [
            r"D:\code\app\.git\HEAD",
            r"D:\code\app\data\clip.mp4",
            r"D:\code\app\node_modules\esbuild\esbuild.exe",
            r"D:\code\app\node_modules\esbuild\x.dll",
            r"D:\code\second\.git",
            r"D:\code\read.txt",
        ];
        let none = InUse::default();
        for (path, answer) in [
            (r"D:\code", Some(HoldsProgram)),
            (r"D:\code\app", Some(Project)),
            (r"D:\code\second", Some(Project)),
            (r"D:\code\app\data\clip.mp4", Some(Project)),
            (r"D:\code\app\node_modules", None),
            (r"D:\code\app\node_modules\esbuild", None),
            (r"D:\code\read.txt", None),
        ] {
            assert_eq!(ask_in(&files, &none, path), answer, "{path}");
        }
    }

    #[test]
    fn a_project_without_git_stays_too() {
        let none = InUse::default();
        for mark in [
            r"D:\app\requirements.txt",
            r"D:\app\package.json",
            r"D:\app\.venv\pyvenv.cfg",
            r"D:\app\App.SLN",
        ] {
            let files = [mark, r"D:\app\data\base.db"];
            for path in [r"D:\app", r"D:\app\data\base.db"] {
                assert_eq!(
                    ask_in(&files, &none, path),
                    Some(Refusal::Project),
                    "{mark}"
                );
            }
        }
        // One such file lying on the desktop says nothing about the rest of it.
        let files = [
            r"C:\Users\a\package.json",
            r"C:\Users\a\Desktop\package.json",
            r"C:\Users\a\Desktop\film.mp4",
        ];
        assert_eq!(ask_in(&files, &none, files[2]), None);
    }

    #[test]
    fn the_persons_own_things_can_be_picked() {
        for path in [
            r"C:\Users\a\Videos\film.mp4",
            r"C:\Users\a\Documents\old\plan.docx",
            r"C:\Users\a\Downloads\setup.exe",
            r"C:\Users\a\code\app\node_modules",
            r"C:\Users\a\AppData\Local\Temp\x.log",
            r"C:\Users\a\AppData\Local\npm-cache",
            r"D:\Films\film.mkv",
            r"D:\Backup",
            r"C:\stuff\what.xyz",
        ] {
            assert_eq!(ask(path, !path.contains('.')), None, "{path}");
        }
    }

    #[test]
    fn walls_hold_and_say_why() {
        use Refusal::*;
        for (path, why) in [
            (r"C:\", MainFolder),
            (r"C:\Windows", Protected),
            (r"C:\Windows\Temp\x.log", Protected),
            (r"C:\Windows\WinSxS\x", Protected),
            (r"C:\Windows.old", Protected),
            (r"D:\WindowsApps\x", Protected),
            (r"C:\PerfLogs", Protected),
            (r"C:\.TOOL\data", Protected),
            (r"C:\$Recycle.Bin", Protected),
            (r"C:\$WinREAgent", Protected),
            (r"C:\Program Files\App", Protected),
            (r"D:\Program Files (x86)\App\app.exe", Protected),
            (r"C:\ProgramData\App", Protected),
            (r"C:\pagefile.sys", Protected),
            (r"C:\Recovery", Protected),
            (r"C:\Users", MainFolder),
            (r"C:\Users\a", MainFolder),
            (r"C:\Users\a\Documents", MainFolder),
            (r"C:\Users\a\code", MainFolder),
            (r"C:\Users\a\NTUSER.DAT", Protected),
            (r"C:\Users\a\.ssh\id_ed25519", Protected),
            (r"C:\Users\a\AppData", Protected),
            (r"C:\Users\a\AppData\Roaming\App", Protected),
            (r"C:\Users\a\code\app\.git", Protected),
            (r"C:\Users\b\Videos\film.mp4", OtherProfile),
            (r"D:\Users\a\Videos\film.mp4", OtherProfile),
            (r"C:\Users\a\OneDrive\Desktop\x.txt", Cloud),
            (r"D:\SteamLibrary\steamapps\common\Game", Game),
            (r"D:\Riot Games", Game),
            (r"C:\XboxGames\Forza", Game),
        ] {
            assert_eq!(ask(path, !path.ends_with(".DAT")), Some(why), "{path}");
        }
        let film = r"C:\Users\a\Videos\film.mp4";
        assert_eq!(ask_as(film, false, None), Some(OtherProfile));
        assert_eq!(ask(r"\\server\film.mp4", false), Some(Protected));
    }

    #[test]
    fn a_folder_with_a_game_library_stays() {
        let files = [r"D:\Games\SteamLibrary\steamapps\common\Game\data.pak"];
        for path in [r"D:\Games\SteamLibrary", r"D:\Games"] {
            assert_eq!(ask_in(&files, &InUse::default(), path), Some(Refusal::Game));
        }
    }

    struct Fake(tempfile::TempDir);

    impl Fake {
        fn new() -> Self {
            Fake(tempfile::tempdir().expect("temp dir"))
        }

        fn real(&self, windows: &str) -> PathBuf {
            below_drive(windows)
                .iter()
                .fold(self.0.path().to_path_buf(), |path, part| path.join(part))
        }

        fn make(&self, windows: &str) {
            let real = self.real(windows);
            std::fs::create_dir_all(real.parent().expect("parent")).expect("mkdir");
            std::fs::write(real, b"x").expect("write");
        }

        fn send(&self, path: &str, is_folder: bool, scanned_at: u64) -> (Result<(), Why>, bool) {
            let checks = Checks {
                on_fixed_drive: &|drive| drive != r"E:\",
                profile: ME,
            };
            let picked = Picked {
                path: path.to_owned(),
                is_folder,
                bytes: 1,
            };
            let mut sent = false;
            let place = |windows: &str| self.real(windows);
            let answer = recycle_at(&picked, scanned_at, &checks, &place, |_| {
                sent = true;
                Ok(())
            });
            (answer, sent)
        }
    }

    #[test]
    fn several_go_one_by_one_and_each_is_asked_about() {
        let fake = Fake::new();
        let names = ["a.mkv", "own.docx", "gone.mkv", "b.mkv", "c.mkv", "d.mkv"];
        let path = |name: &str| format!(r"D:\Films\{name}");
        for name in names.iter().filter(|n| **n != "gone.mkv") {
            fake.make(&path(name));
        }
        let picked = names.map(|name| Picked {
            path: path(name),
            is_folder: false,
            bytes: 10,
        });
        let checks = Checks {
            on_fixed_drive: &|_| true,
            profile: ME,
        };
        let place = |windows: &str| fake.real(windows);
        let mut sent = Vec::new();
        let outcome = several_at(
            &picked,
            later(),
            &checks,
            &place,
            |index| match index {
                1 => Err(Why::Personal),
                _ => Ok(()),
            },
            |real| {
                sent.push(real.to_path_buf());
                if real.ends_with("b.mkv") {
                    return Err(Why::Busy);
                }
                Ok(())
            },
            |done| done < 5,
        );
        // What the rules refuse, and what is not there, never reaches the Recycle Bin.
        let tried = ["a.mkv", "b.mkv", "c.mkv"].map(|name| fake.real(&path(name)));
        assert_eq!(sent, tried);
        assert_eq!((outcome.recycled, outcome.recycled_bytes), (2, 20));
        let gone: Vec<_> = outcome.gone.iter().map(|g| g.path.clone()).collect();
        assert_eq!(gone, [path("a.mkv"), path("c.mkv")]);
        let left: Vec<_> = outcome.left.iter().map(|l| (&*l.path, l.why)).collect();
        assert_eq!(
            left,
            [
                (&*path("own.docx"), Why::Personal),
                (&*path("gone.mkv"), Why::Changed),
                (&*path("b.mkv"), Why::Busy),
            ]
        );
        assert_eq!(outcome.not_reached, 1);
    }

    fn later() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs()
            + 60
    }

    #[test]
    fn looks_at_the_disk_once_more() {
        let fake = Fake::new();
        fake.make(r"D:\Films\a.mkv");
        fake.make(r"D:\Films\deep\b.mkv");
        let now = later();
        assert_eq!(fake.send(r"D:\Films\a.mkv", false, now), (Ok(()), true));
        assert_eq!(fake.send(r"D:\Films", true, now), (Ok(()), true));
        // Something in it changed after the scan began.
        let before = now - 3_600;
        let changed = (Err(Why::Changed), false);
        assert_eq!(fake.send(r"D:\Films\a.mkv", false, before), changed);
        assert_eq!(fake.send(r"D:\Films", true, before), changed);
        // Gone, or a file where a folder was.
        assert_eq!(fake.send(r"D:\Films\gone.mkv", false, now), changed);
        assert_eq!(fake.send(r"D:\Films\a.mkv", true, now), changed);
        // Another drive than a fixed one, and a path Windows would read otherwise.
        let no = (Err(Why::NotAllowed), false);
        assert_eq!(fake.send(r"E:\Films\a.mkv", false, now), no);
        assert_eq!(fake.send(r"D:\Films\..\Films\a.mkv", false, now), no);
        assert_eq!(fake.send(r"C:\Users\b\Videos\a.mkv", false, now), no);
    }

    #[cfg(unix)]
    #[test]
    fn links_stop_it() {
        let fake = Fake::new();
        fake.make(r"D:\Films\a.mkv");
        let link = fake.real(r"D:\Films\link");
        std::os::unix::fs::symlink("/", link).expect("symlink");
        let stopped = (Err(Why::Link), false);
        assert_eq!(fake.send(r"D:\Films", true, later()), stopped);
        assert_eq!(fake.send(r"D:\Films\link\tmp", true, later()), stopped);
    }
}
