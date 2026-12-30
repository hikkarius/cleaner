//! Games and programs installed on a drive: how much each takes and when the person last started it.
//!
//! What is installed comes from Windows' own list, Steam's and Epic's library files. Sizes come from the scan.
//! Steam writes down when each game was played; for the rest the hints are Explorer's own count of
//! started programs (UserAssist) and those of [`crate::opened`]. Only reads: removing a program is up
//! to Windows or its launcher.

use crate::classify::{Kind, below_drive, classify, drive_of};
use crate::in_use::is_inside;
#[cfg(any(windows, test))]
use crate::in_use::{is_shared, program_of, tidy};
use crate::scan::{FolderNode, Place};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
#[cfg(any(windows, test))]
use std::path::Path;

/// Programs without a known folder are only worth a mention from this size on.
const MIN_UNPLACED: u64 = 100 * 1024 * 1024;

/// One program as its installer or launcher wrote it down.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Installed {
    name: String,
    /// Its folder, a lowercase full path, when known.
    folder: Option<String>,
    /// Its main program file, a lowercase full path, when known.
    file: Option<String>,
    is_game: bool,
    /// Its number in Steam.
    steam: Option<u32>,
    /// When Steam last started it, seconds since 1970.
    played: Option<u64>,
    /// The size its installer names.
    said_bytes: u64,
}

/// What this computer knows of its programs.
#[derive(Debug, Default)]
pub struct Known {
    installed: Vec<Installed>,
    /// Lowercase full path of a program file → when the person last started it.
    starts: HashMap<String, u64>,
    /// Program files that start with Windows, as lowercase full paths.
    with_windows: HashSet<String>,
}

/// One game or program on the scanned drive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Program {
    pub title: String,
    /// Folder names from the scanned root down to the folder it lies in, and its folder's own name.
    pub folders: Vec<String>,
    pub name: String,
    /// What its folder takes, without other programs inside it (Steam's games lie in Steam's folder), and with
    /// what Steam's users made for the game.
    pub bytes: u64,
    pub is_game: bool,
    /// Its number in Steam, for games from there.
    pub steam: Option<u32>,
    /// When it was last started, in seconds since 1970; `None` when nothing tells.
    pub started: Option<u64>,
    /// It or a part of it starts by itself with Windows; `started` is then only a start by hand.
    pub with_windows: bool,
}

/// The programs of one drive, biggest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Programs {
    pub list: Vec<Program>,
    /// How many bigger programs do not say where they lie, so they are not in the list.
    pub unplaced: usize,
}

/// The installed programs that lie in `tree`, which is at `base`.
pub fn find(tree: &FolderNode, base: &Place, known: &Known) -> Programs {
    let mut unplaced = 0;
    // One folder is one program, even when Windows lists its parts apart.
    let mut placed: Vec<(&Installed, String, Vec<String>, u64)> = Vec::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for program in &known.installed {
        let Some(folder) = &program.folder else {
            unplaced += usize::from(program.said_bytes >= MIN_UNPLACED);
            continue;
        };
        if !drive_of(folder).eq_ignore_ascii_case(base.drive) {
            continue;
        }
        if let Some(&at) = seen.get(folder.as_str()) {
            // OneDrive's folder has its photo part listed too: the program is the one the folder is named after.
            let before = placed[at].0;
            if !before.is_game && !is_named_after(before, folder) && is_named_after(program, folder)
            {
                placed[at].0 = program;
            }
            continue;
        }
        match descend(tree, base.below, &below_drive(folder)) {
            Some((names, found)) if !names.is_empty() => {
                seen.insert(folder, placed.len());
                placed.push((program, folder.clone(), names, found.bytes));
            }
            _ => {}
        }
    }

    // The program each path belongs to: the one in the deepest folder around it.
    let folders: Vec<String> = placed
        .iter()
        .map(|(_, folder, ..)| folder.clone())
        .collect();
    let owner = |path: &str, but: Option<usize>| {
        (0..folders.len())
            .filter(|&at| Some(at) != but && is_inside(path, &folders[at]))
            .max_by_key(|&at| folders[at].len())
    };
    let mut inside = vec![0u64; placed.len()];
    for (at, (_, folder, _, bytes)) in placed.iter().enumerate() {
        if let Some(outer) = owner(folder, Some(at)) {
            inside[outer] += bytes;
        }
    }
    // What Steam's users made for a game lies apart from it, still in Steam's folder.
    for (program, folder, _, bytes) in &mut placed {
        let workshop = program.steam.and_then(|id| {
            let (steamapps, _) = folder.rsplit_once("\\common\\")?;
            Some(format!("{steamapps}\\workshop\\content\\{id}"))
        });
        if let Some(workshop) = workshop
            && let Some((_, found)) = descend(tree, base.below, &below_drive(&workshop))
        {
            if let Some(outer) = owner(&workshop, None) {
                inside[outer] += found.bytes;
            }
            *bytes += found.bytes;
        }
    }
    let by_itself: HashSet<usize> = known
        .with_windows
        .iter()
        .filter_map(|file| owner(file, None))
        .collect();
    let mut started: Vec<Option<u64>> = placed.iter().map(|(p, ..)| p.played).collect();
    let mut note = |at: usize, when: Option<u64>| {
        // Steam knows better than any hint.
        if placed[at].0.steam.is_none() {
            started[at] = started[at].max(when);
        }
    };
    // Not the time a file was read: antivirus and updates read programs too.
    let hint = |file: &str| base.history.for_file(file, None).map(|opened| opened.at);
    // A file that starts with Windows says nothing of use, and hints count such starts too.
    let by_hand = |file: &str| !is_installer(file) && !known.with_windows.contains(file);
    for (file, &at) in known.starts.iter().filter(|(file, _)| by_hand(file)) {
        if let Some(program) = owner(file, None) {
            note(program, Some(at));
            if !by_itself.contains(&program) {
                note(program, hint(file));
            }
        }
    }
    for (at, (program, ..)) in placed.iter().enumerate() {
        if !by_itself.contains(&at) {
            note(at, program.file.as_deref().and_then(hint));
        }
    }

    let mut list: Vec<Program> = placed
        .into_iter()
        .enumerate()
        .map(|(at, (program, folder, mut folders, bytes))| Program {
            title: program.name.clone(),
            name: folders.pop().unwrap_or_default(),
            folders,
            bytes: bytes.saturating_sub(inside[at]),
            is_game: program.is_game || classify(&below_drive(&folder), true).kind == Kind::Games,
            steam: program.steam,
            started: started[at],
            with_windows: by_itself.contains(&at),
        })
        .filter(|program| program.bytes > 0)
        .collect();
    list.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.title.cmp(&b.title)));
    Programs { list, unplaced }
}

/// Whether the last name of the program's folder is in its title: `…\Microsoft\OneDrive`, "Microsoft OneDrive".
fn is_named_after(program: &Installed, folder: &str) -> bool {
    let name = folder.rsplit('\\').next().unwrap_or_default();
    program.name.to_lowercase().contains(name)
}

/// NTFS names are the same whatever the case.
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

/// The folder at `below` (names below the drive) in `tree`, which itself lies at `base`, with its names as they
/// are written on the disk.
fn descend<'a>(
    tree: &'a FolderNode,
    base: &[String],
    below: &[String],
) -> Option<(Vec<String>, &'a FolderNode)> {
    let inside = below.len() >= base.len() && base.iter().zip(below).all(|(a, b)| same(a, b));
    let mut names = Vec::new();
    let mut folder = tree;
    for name in below.get(base.len()..).filter(|_| inside)? {
        folder = folder.folders.iter().find(|f| same(&f.name, name))?;
        names.push(folder.name.clone());
    }
    Some((names, folder))
}

/// Whether the file sets a program up or removes it; starting it is not using the program.
fn is_installer(file: &str) -> bool {
    let name = file.rsplit('\\').next().unwrap_or_default();
    ["unins", "setup", "install"]
        .iter()
        .any(|word| name.contains(word))
}

/// The folder of a program from what Windows' list says: where it was installed, else where its icon is.
#[cfg(any(windows, test))]
fn folder_of(location: Option<&str>, icon: Option<&str>) -> Option<String> {
    let usable = |folder: &String| {
        !is_shared(folder)
            && !below_drive(folder)
                .first()
                .is_some_and(|top| top == "windows")
            && !folder.contains("\\package cache\\")
            && !folder.contains("\\installshield installation information\\")
    };
    let told = location.and_then(tidy).filter(usable);
    told.or_else(|| {
        let file = icon.and_then(program_of)?;
        let mut folder = file.rsplit_once('\\')?.0;
        // The program file often lies in a part of the program's folder, or in one for its version.
        let is_part = |name: &str| {
            let is_version =
                name.contains('.') && name.chars().all(|c| c == '.' || c.is_ascii_digit());
            is_version || ["bin", "app", "x64", "win64", "resources"].contains(&name)
        };
        // Such as `…\obs-studio\bin\64bit\obs64.exe`.
        folder = folder.strip_suffix("\\64bit").unwrap_or(folder);
        if let Some((outer, name)) = folder.rsplit_once('\\')
            && is_part(name)
            && !is_shared(outer)
        {
            folder = outer;
        }
        Some(folder.to_owned()).filter(usable)
    })
}

/// The values of a Steam text file (`.acf`, `.vdf`) as `(path of names, value)`, names in lowercase:
/// `"AppState" { "name" "Dota 2" }` gives `(["appstate", "name"], "Dota 2")`.
#[cfg(any(windows, test))]
fn steam_values(text: &str) -> Vec<(Vec<String>, String)> {
    let mut found = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut name: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next().filter(|&c| c != '"') {
                    word.extend(if c == '\\' { chars.next() } else { Some(c) });
                }
                match name.take() {
                    Some(name) => {
                        let mut at = path.clone();
                        at.push(name);
                        found.push((at, word));
                    }
                    None => name = Some(word.to_lowercase()),
                }
            }
            '{' => path.push(name.take().unwrap_or_default()),
            '}' => {
                path.pop();
            }
            _ => {}
        }
    }
    found
}

/// A game from its `appmanifest_570.acf` in the library folder `steamapps`.
#[cfg(any(windows, test))]
fn steam_game(manifest: &str, steamapps: &str) -> Option<Installed> {
    /// Files that games share, not a game.
    const SHARED_FILES: u32 = 228_980;
    let values: HashMap<String, String> = steam_values(manifest)
        .into_iter()
        .filter(|(path, _)| path.len() == 2)
        .filter_map(|(mut path, value)| Some((path.pop()?, value)))
        .collect();
    let id = values.get("appid")?.parse().ok()?;
    let folder = tidy(&format!(
        "{steamapps}\\common\\{}",
        values.get("installdir")?
    ))?;
    (id != SHARED_FILES).then(|| Installed {
        name: values.get("name").cloned().unwrap_or_default(),
        folder: Some(folder),
        is_game: true,
        steam: Some(id),
        played: values.get("lastplayed").and_then(|at| played(at)),
        ..Installed::default()
    })
}

/// A time in Steam's files; 0 is never.
#[cfg(any(windows, test))]
fn played(at: &str) -> Option<u64> {
    at.parse().ok().filter(|&at| at > 0)
}

/// When each game was last played by one account, from its `localconfig.vdf`.
#[cfg(any(windows, test))]
fn steam_plays(config: &str) -> Vec<(u32, u64)> {
    steam_values(config)
        .into_iter()
        .filter_map(|(path, value)| match path.as_slice() {
            [.., apps, id, name] if apps == "apps" && name == "lastplayed" => {
                Some((id.parse().ok()?, played(&value)?))
            }
            _ => None,
        })
        .collect()
}

/// A game from one of Epic's `.item` files.
#[cfg(any(windows, test))]
fn epic_game(item: &str) -> Option<Installed> {
    let item: serde_json::Value = serde_json::from_str(item).ok()?;
    let text = |name: &str| item.get(name)?.as_str();
    let folder = tidy(text("InstallLocation")?)?;
    let file = text("LaunchExecutable")
        .filter(|file| !file.is_empty())
        .and_then(|file| tidy(&format!("{folder}\\{file}")));
    Some(Installed {
        name: text("DisplayName")?.to_owned(),
        folder: Some(folder),
        file,
        is_game: true,
        ..Installed::default()
    })
}

/// What was started and when, from one value of UserAssist: the name, in ROT13, is a program file, a shortcut or
/// the program's own name; the last start lies in its data as a Windows time.
#[cfg(any(windows, test))]
fn start(name: &str, data: &[u8]) -> Option<(String, u64)> {
    /// Seconds from 1601, where Windows' time begins, to 1970.
    const TO_1970: u64 = 11_644_473_600;
    /// Windows writes its known folders as numbers. For a shortcut the end of the path is enough.
    const FOLDERS: [(&str, &str); 5] = [
        (
            "{6d809377-6af0-444b-8957-a3773f02200e}",
            r"c:\program files",
        ),
        (
            "{7c5a40ef-a0fb-4bfc-874a-c0f2e0b9fa8e}",
            r"c:\program files (x86)",
        ),
        (
            "{a77f5d77-2e2b-44c3-a6a2-aba601054a51}",
            r"\start menu\programs",
        ),
        (
            "{0139d44e-6afe-49f2-8690-3dafcae6ffb8}",
            r"\start menu\programs",
        ),
        (
            "{9e3995ab-1f9c-4f13-b827-48b24b6c7174}",
            r"\quick launch\user pinned",
        ),
    ];
    let mut name = name
        .chars()
        .map(|c| match c {
            'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
            'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
            _ => c,
        })
        .collect::<String>()
        .to_lowercase();
    for (folder, place) in FOLDERS {
        if let Some(rest) = name.strip_prefix(folder) {
            name = format!("{place}{rest}");
        }
    }
    let time = u64::from_le_bytes(data.get(60..68)?.try_into().ok()?);
    let at = (time / 10_000_000).checked_sub(TO_1970)?;
    Some((name, at))
}

/// Which program files were started and when, from what [`start`] read. `shortcuts` are their paths with what they
/// point to.
#[cfg(any(windows, test))]
fn started_files(
    starts: impl IntoIterator<Item = (String, u64)>,
    shortcuts: &[(String, String)],
) -> HashMap<String, u64> {
    let mut found = HashMap::new();
    for (name, at) in starts {
        let file = if name.ends_with(".lnk") {
            let shortcut = shortcuts
                .iter()
                .find(|(path, _)| path.to_lowercase().ends_with(&name));
            shortcut.and_then(|(_, target)| tidy(target))
        } else if let Some(app) = name.strip_prefix("com.squirrel.") {
            // Such as `com.squirrel.discord.discord`: its shortcut points to `…\Discord\Update.exe`.
            let folder = format!("\\{}\\", app.split('.').next().unwrap_or_default());
            let mut targets = shortcuts.iter().filter_map(|(_, target)| tidy(target));
            targets.find(|target| target.contains(&folder))
        } else {
            tidy(&name)
        };
        if let Some(file) = file.filter(|file| file.ends_with(".exe")) {
            let newest = found.entry(file).or_insert(at);
            *newest = at.max(*newest);
        }
    }
    found
}

/// The folder a program's shortcut leads to, for a program that does not say where it lies: the shortcut has its
/// name, perhaps without the version.
#[cfg(any(windows, test))]
fn folder_by_shortcut(title: &str, shortcuts: &[(String, String)]) -> Option<String> {
    let title = title.to_lowercase();
    let names = |path: &str| {
        let path = path.to_lowercase();
        let name = path
            .rsplit('\\')
            .next()
            .and_then(|name| name.strip_suffix(".lnk"));
        name.and_then(|name| title.strip_prefix(name))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    let mut named = shortcuts.iter().filter(|(path, _)| names(path));
    named.find_map(|(_, target)| folder_of(None, Some(target)))
}

/// The games in the library folder `steamapps`.
#[cfg(any(windows, test))]
fn steam_library(steamapps: &Path) -> Vec<Installed> {
    let place = steamapps.to_string_lossy();
    let is_manifest = |name: &str| name.starts_with("appmanifest_") && name.ends_with(".acf");
    texts_in(steamapps, is_manifest)
        .iter()
        .filter_map(|text| steam_game(text, &place))
        .collect()
}

/// The text of the files in `folder` whose names fit.
#[cfg(any(windows, test))]
fn texts_in(folder: &Path, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| fits(&entry.file_name().to_string_lossy()))
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .collect()
}

impl Known {
    /// Asks this computer. Empty outside Windows.
    pub fn gather() -> Known {
        #[cfg(windows)]
        {
            // The launchers first: they know their games better than Windows' list does.
            let shortcuts = crate::in_use::shortcuts();
            let mut installed = win::steam_games();
            installed.extend(win::epic_games());
            installed.extend(win::listed(&shortcuts));
            Known {
                installed,
                starts: started_files(win::starts(), &shortcuts),
                with_windows: crate::in_use::starting_with_windows()
                    .iter()
                    .filter_map(|command| program_of(command))
                    .collect(),
            }
        }
        #[cfg(not(windows))]
        {
            Known::default()
        }
    }
}

/// Opens the place where the person removes a program: its page in Steam, or Windows' list of
/// programs. Removes nothing. `false` when it could not.
#[cfg(windows)]
pub fn open_remover(steam: Option<u32>) -> bool {
    crate::pick::explorer(&match steam {
        Some(id) => format!("steam://nav/games/details/{id}"),
        None => "ms-settings:appsfeatures".to_owned(),
    })
}

#[cfg(windows)]
mod win {
    use super::{
        Installed, epic_game, folder_by_shortcut, folder_of, start, steam_library, steam_plays,
        steam_values, texts_in,
    };
    use crate::in_use::program_of;
    use crate::registry::{Key, UNINSTALL, subkeys};
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SAM_FLAGS};

    /// The list in Settings → Apps, without parts of Windows, updates and hidden parts of programs.
    pub(super) fn listed(shortcuts: &[(String, String)]) -> Vec<Installed> {
        subkeys(UNINSTALL)
            .iter()
            .filter(|key| {
                key.number("SystemComponent") != Some(1)
                    && key.text("ParentKeyName").is_none_or(|p| p.is_empty())
            })
            .filter_map(|key| {
                let icon = key.text("DisplayIcon");
                let name = key.text("DisplayName").filter(|name| !name.is_empty())?;
                let told = folder_of(key.text("InstallLocation").as_deref(), icon.as_deref());
                Some(Installed {
                    folder: told.or_else(|| folder_by_shortcut(&name, shortcuts)),
                    name,
                    file: icon.as_deref().and_then(program_of),
                    said_bytes: u64::from(key.number("EstimatedSize").unwrap_or(0)) * 1024,
                    ..Installed::default()
                })
            })
            .collect()
    }

    /// The games in every Steam library, with the newest time any account here played them.
    pub(super) fn steam_games() -> Vec<Installed> {
        let steam = Key::open(HKEY_CURRENT_USER, r"Software\Valve\Steam", REG_SAM_FLAGS(0))
            .and_then(|key| key.text("SteamPath"));
        let Some(steam) = steam.map(|path| PathBuf::from(path.replace('/', "\\"))) else {
            return Vec::new();
        };
        let list = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf"));
        let mut libraries = vec![steam.clone()];
        for (path, value) in steam_values(&list.unwrap_or_default()) {
            if path.last().is_some_and(|name| name == "path") {
                libraries.push(PathBuf::from(value));
            }
        }
        let mut plays: HashMap<u32, u64> = HashMap::new();
        for account in std::fs::read_dir(steam.join("userdata"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let config = account.path().join(r"config\localconfig.vdf");
            for (id, at) in steam_plays(&std::fs::read_to_string(config).unwrap_or_default()) {
                let newest = plays.entry(id).or_insert(at);
                *newest = at.max(*newest);
            }
        }
        let mut games: Vec<Installed> = libraries
            .iter()
            .flat_map(|library| steam_library(&library.join("steamapps")))
            .collect();
        for game in &mut games {
            game.played = game
                .played
                .max(game.steam.and_then(|id| plays.get(&id).copied()));
        }
        games
    }

    pub(super) fn epic_games() -> Vec<Installed> {
        let Some(data) = std::env::var_os("ProgramData") else {
            return Vec::new();
        };
        let items = Path::new(&data).join(r"Epic\EpicGamesLauncher\Data\Manifests");
        texts_in(&items, |name| name.ends_with(".item"))
            .iter()
            .filter_map(|item| epic_game(item))
            .collect()
    }

    /// What the person started from the Start menu, the taskbar, the desktop or Explorer: programs, then shortcuts.
    pub(super) fn starts() -> Vec<(String, u64)> {
        const LISTS: [&str; 2] = [
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}\Count",
        ];
        LISTS
            .iter()
            .filter_map(|list| Key::open(HKEY_CURRENT_USER, list, REG_SAM_FLAGS(0)))
            .flat_map(|key| key.bytes())
            .filter_map(|(name, data)| start(&name, &data))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::tests::tree_of;

    fn program(name: &str, folder: &str) -> Installed {
        Installed {
            name: name.to_owned(),
            folder: folder_of(Some(folder), None),
            ..Installed::default()
        }
    }

    fn found(tree: &FolderNode, known: &Known) -> Programs {
        let (history, in_use) = (History::with_access(0), InUse::default());
        let base = Place {
            drive: "C:",
            below: &[],
            history: &history,
            profile: None,
            in_use: &in_use,
            around: None,
        };
        find(tree, &base, known)
    }

    #[test]
    fn a_game_is_not_counted_twice_inside_its_launcher() {
        let tree = tree_of(&[
            r"Program Files (x86)\Steam\steam.exe",
            r"Program Files (x86)\Steam\steamapps\common\dota 2 beta\1.vpk",
            r"Program Files (x86)\Steam\steamapps\common\dota 2 beta\2.vpk",
            r"Program Files (x86)\Steam\steamapps\common\dota 2 beta\3.vpk",
        ]);
        let steamapps = r"c:\Program Files (x86)\Steam\steamapps";
        let manifest = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Dota 2\"\n\t\"installdir\"\t\t\"dota 2 beta\"\n\t\"LastPlayed\"\t\t\"1700000000\"\n\t\"UserConfig\" { \"name\" \"no\" }\n}";
        let game = steam_game(manifest, steamapps).expect("a game");
        let known = Known {
            installed: vec![
                game.clone(),
                program("Dota 2 again", game.folder.as_deref().unwrap_or_default()),
                program("Steam", r"C:\Program Files (x86)\Steam"),
            ],
            ..Known::default()
        };
        let programs = found(&tree, &known).list;
        assert_eq!(programs.len(), 2);
        let dota = &programs[0];
        assert_eq!(
            (dota.title.as_str(), dota.bytes, dota.started),
            ("Dota 2", 3, Some(1_700_000_000))
        );
        assert!(dota.is_game && dota.steam == Some(570));
        assert_eq!(dota.name, "dota 2 beta");
        assert_eq!(dota.folders.last().map(String::as_str), Some("common"));
        assert_eq!((programs[1].bytes, programs[1].is_game), (1, false));
    }

    #[test]
    fn what_steam_users_made_for_a_game_counts_to_the_game() {
        let tree = tree_of(&[
            r"Steam\steam.exe",
            r"Steam\steamapps\common\Game\1.vpk",
            r"Steam\steamapps\workshop\content\570\7\map.vpk",
            r"Steam\steamapps\workshop\content\570\8\map.vpk",
            r"Steam\steamapps\workshop\content\999\9\map.vpk",
        ]);
        let game = Installed {
            steam: Some(570),
            ..program("Game", r"C:\Steam\steamapps\common\Game")
        };
        let known = Known {
            installed: vec![game, program("Steam", r"C:\Steam")],
            ..Known::default()
        };
        let programs = found(&tree, &known).list;
        let sizes: Vec<_> = programs
            .iter()
            .map(|p| (p.title.as_str(), p.bytes))
            .collect();
        assert_eq!(sizes, [("Game", 3), ("Steam", 2)]);
    }

    #[test]
    fn only_a_start_by_hand_counts_for_a_program_that_starts_with_windows() {
        let tree = tree_of(&[r"Tools\Vpn\vpn.exe", r"Tools\Chat\chat.exe"]);
        let known = Known {
            installed: vec![
                program("Vpn", r"C:\Tools\Vpn"),
                program("Chat", r"C:\Tools\Chat"),
            ],
            starts: HashMap::from([
                (r"c:\tools\vpn\vpn.exe".to_owned(), 100),
                (r"c:\tools\vpn\service.exe".to_owned(), 900),
                (r"c:\tools\chat\chat.exe".to_owned(), 900),
            ]),
            with_windows: HashSet::from([
                r"c:\tools\vpn\service.exe".to_owned(),
                r"c:\tools\chat\chat.exe".to_owned(),
            ]),
        };
        let programs = found(&tree, &known).list;
        let told: Vec<_> = programs
            .iter()
            .map(|p| (p.title.as_str(), p.started, p.with_windows))
            .collect();
        assert_eq!(told, [("Chat", None, true), ("Vpn", Some(100), true)]);
    }

    #[test]
    fn the_newest_start_of_its_own_files_counts() {
        let tree = tree_of(&[
            r"Tools\App\app.exe",
            r"Tools\App\unins000.exe",
            r"Tools\Other\other.exe",
        ]);
        let known = Known {
            installed: vec![
                program("App", r"C:\tools\APP"),
                program("Other", r"C:\Tools\Other\"),
                program("Elsewhere", r"D:\Tools\App"),
                program("Gone", r"C:\Tools\Gone"),
            ],
            starts: HashMap::from([
                (r"c:\tools\app\app.exe".to_owned(), 100),
                (r"c:\tools\app\more\x.exe".to_owned(), 70),
                (r"c:\tools\app\unins000.exe".to_owned(), 900),
            ]),
            with_windows: HashSet::from([r"c:\tools\other\other.exe".to_owned()]),
        };
        let programs = found(&tree, &known).list;
        let told: Vec<_> = programs
            .iter()
            .map(|p| (p.title.as_str(), p.started, p.with_windows))
            .collect();
        assert_eq!(told, [("App", Some(100), false), ("Other", None, true)]);
    }

    #[test]
    fn a_big_program_without_a_folder_is_only_counted() {
        let nowhere = |said_bytes| Installed {
            said_bytes,
            ..Installed::default()
        };
        let known = Known {
            installed: vec![nowhere(MIN_UNPLACED), nowhere(10)],
            ..Known::default()
        };
        let programs = found(&tree_of(&[r"a\b"]), &known);
        assert_eq!((programs.list.len(), programs.unplaced), (0, 1));
    }

    #[test]
    fn finds_the_folder_of_a_program() {
        let app = Some(r"c:\program files\app".to_owned());
        for (location, icon, folder) in [
            (Some(r#""C:\Program Files\App\""#), None, app.clone()),
            (
                Some(""),
                Some(r"C:\Program Files\App\bin\app.exe,0"),
                app.clone(),
            ),
            (
                Some(r"C:\Program Files"),
                Some(r"C:\Program Files\App\app.ico"),
                app,
            ),
            (None, Some(r"C:\Windows\Installer\{1}\app.ico"), None),
            (None, Some(r"C:\ProgramData\Package Cache\{1}\x.exe"), None),
            (
                None,
                Some(r"C:\Tools\App\26.1.0\setup.exe"),
                Some(r"c:\tools\app".to_owned()),
            ),
            (
                None,
                Some(r"C:\Tools\Studio\bin\64bit\studio64.exe,0"),
                Some(r"c:\tools\studio".to_owned()),
            ),
            (
                None,
                Some(r"C:\Tools\App\x64\app.exe"),
                Some(r"c:\tools\app".to_owned()),
            ),
            (None, None, None),
        ] {
            assert_eq!(folder_of(location, icon), folder, "{location:?} {icon:?}");
        }
    }

    #[test]
    fn reads_what_steam_wrote() {
        let list = r#""libraryfolders" { "0" { "path" "D:\\Steam Games" "apps" { "570" "1" } } }"#;
        assert_eq!(
            steam_values(list)[0],
            (
                ["libraryfolders", "0", "path"].map(str::to_owned).to_vec(),
                r"D:\Steam Games".to_owned()
            )
        );
        let config = r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
            "570" { "LastPlayed" "1700000000" "Playtime" "5" } "20900" { "LastPlayed" "0" } } } } } }"#;
        assert_eq!(steam_plays(config), [(570, 1_700_000_000)]);
        // Broken files give nothing, and never a panic.
        for broken in ["", "}}}", "\"a", "{\"a\" \"b\\"] {
            assert_eq!(steam_game(broken, r"C:\x"), None);
            assert!(steam_plays(broken).is_empty());
        }
    }

    #[test]
    fn reads_a_steam_library_from_its_folder() {
        let folder = tempfile::tempdir().expect("a folder");
        let write = |name: &str, text: &str| std::fs::write(folder.path().join(name), text);
        write(
            "appmanifest_1.acf",
            r#""AppState" { "appid" "1" "installdir" "G" }"#,
        )
        .expect("written");
        write("libraryfolders.vdf", "").expect("written");
        assert_eq!(texts_in(folder.path(), |n| n.ends_with(".acf")).len(), 1);
        // Outside Windows its folder has no drive letter, so there is no game in it.
        assert_eq!(
            steam_library(folder.path()).len(),
            usize::from(cfg!(windows))
        );
    }

    #[test]
    fn reads_what_epic_wrote() {
        let item = r#"{"DisplayName":"A Game","InstallLocation":"D:\\Epic\\AGame","LaunchExecutable":"Bin/game.exe"}"#;
        let game = epic_game(item).expect("a game");
        assert_eq!(game.folder.as_deref(), Some(r"d:\epic\agame"));
        assert_eq!(game.file.as_deref(), Some(r"d:\epic\agame\bin\game.exe"));
        assert_eq!(epic_game("{}"), None);
    }

    #[test]
    fn reads_when_a_program_was_started() {
        let mut data = vec![0u8; 72];
        data[60..68]
            .copy_from_slice(&((1_700_000_000 + 11_644_473_600u64) * 10_000_000).to_le_bytes());
        assert_eq!(
            start(r"{6Q809377-6NS0-444O-8957-N3773S02200R}\Ncc\ncc.rkr", &data),
            Some((r"c:\program files\app\app.exe".to_owned(), 1_700_000_000))
        );
        assert_eq!(start(r"Q:\Ncc\ncc.rkr", &[0; 72]), None);
        assert_eq!(start(r"Q:\Ncc\ncc.rkr", &data[..20]), None);
    }

    #[test]
    fn starts_by_shortcut_and_by_name_lead_to_the_program() {
        let shortcuts = [
            (
                r"C:\Users\a\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Chat.lnk",
                r"C:\Users\a\AppData\Local\Chat\Update.exe",
            ),
            (
                r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Edit\Edit.lnk",
                r"C:\Program Files\Edit\edit.exe",
            ),
        ]
        .map(|(path, target)| (path.to_owned(), target.to_owned()));
        let starts = [
            (r"\start menu\programs\edit\edit.lnk", 5),
            (r"c:\program files\edit\edit.exe", 9),
            (r"\start menu\programs\gone.lnk", 7),
            ("com.squirrel.chat.chat", 3),
            ("ueme_ctlsession", 8),
        ]
        .map(|(name, at)| (name.to_owned(), at));
        assert_eq!(
            started_files(starts, &shortcuts),
            HashMap::from([
                (r"c:\program files\edit\edit.exe".to_owned(), 9),
                (r"c:\users\a\appdata\local\chat\update.exe".to_owned(), 3),
            ])
        );
        let edit = Some(r"c:\program files\edit".to_owned());
        assert_eq!(folder_by_shortcut("Edit 3.1", &shortcuts), edit);
        assert_eq!(folder_by_shortcut("Editor", &shortcuts), None);
    }

    #[test]
    fn a_folder_two_programs_name_belongs_to_its_namesake() {
        let known = Known {
            installed: vec![
                program("Photos", r"C:\Tools\OneDrive"),
                program("Microsoft OneDrive", r"C:\Tools\OneDrive"),
                program("Another part", r"C:\Tools\OneDrive"),
            ],
            ..Known::default()
        };
        let programs = found(&tree_of(&[r"Tools\OneDrive\x.exe"]), &known).list;
        assert_eq!(programs.len(), 1);
        assert_eq!(programs[0].title, "Microsoft OneDrive");
    }

    /// On Windows itself: the list is read, and nothing wide is taken for a program.
    #[cfg(windows)]
    #[test]
    fn asks_this_computer() {
        let known = Known::gather();
        let folders: Vec<_> = known
            .installed
            .iter()
            .filter_map(|p| p.folder.as_deref())
            .collect();
        assert!(!folders.is_empty());
        assert!(!folders.contains(&r"c:\program files"));
        println!(
            "{} programs, {} starts, {} with Windows",
            known.installed.len(),
            known.starts.len(),
            known.with_windows.len()
        );
    }
}
