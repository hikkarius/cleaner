//! One thing the person picks by hand on the map or in a list, to send to the Recycle Bin.
//!
//! Wider than [`crate::clean`], which only offers what programs make again: here the person may also
//! part with their own files. So the walls differ: Windows, programs and their data, whole main
//! folders, other people's profiles, OneDrive and games of a launcher can never be picked, and the
//! window says why. What passes is checked once more on the disk, just before it goes.

use crate::classify::{Class, Kind, Safety};
use crate::clean::{Checks, Why, is_protected, own_place, still_there};
use crate::scan::FolderNode;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Why a thing can never be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Windows, a program or its data.
    Protected,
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

/// Why the thing at `below` on `drive` (`C:`) can't be picked; `None` when it can. `class` is what
/// it is, `folder` its contents when it is a folder, `profile` the person's own `C:\Users\artur`.
pub fn refusal(
    drive: &str,
    below: &[String],
    class: Class,
    folder: Option<&FolderNode>,
    profile: Option<&str>,
) -> Option<Refusal> {
    let is = |index: usize, name: &str| {
        below
            .get(index)
            .is_some_and(|p| p.eq_ignore_ascii_case(name))
    };
    let Some(top) = below.first() else {
        return Some(Refusal::MainFolder);
    };
    if drive.is_empty() {
        return Some(Refusal::Protected);
    }
    let in_users = is(0, "Users");
    if in_users {
        if below.len() == 1 {
            return Some(Refusal::MainFolder);
        }
        if !own_place(drive, below, profile) {
            return Some(Refusal::OtherProfile);
        }
        if below.len() == 2 {
            return Some(Refusal::MainFolder);
        }
        if below[2].to_lowercase().starts_with("onedrive") {
            return Some(Refusal::Cloud);
        }
    }
    let holds_games = folder.is_some_and(|f| {
        f.folders
            .iter()
            .any(|sub| sub.name.eq_ignore_ascii_case("steamapps"))
    });
    let of_launcher = LAUNCHERS.iter().any(|name| top.eq_ignore_ascii_case(name));
    if class.kind == Kind::Games || holds_games || of_launcher {
        return Some(Refusal::Game);
    }
    // Names Windows keeps for itself start with `$`; what an update left behind, only Windows removes.
    let of_windows = top.starts_with('$') || is(0, "Windows") || is(0, "Windows.old");
    if class.safety == Safety::Keep || class.kind == Kind::System || of_windows {
        return Some(Refusal::Protected);
    }
    if !in_users {
        return is_protected(&full(drive, below)).then_some(Refusal::Protected);
    }
    // Settings of programs live in `AppData` and in folders such as `.ssh`.
    if below[2].starts_with('.') || (is(2, "AppData") && is_protected(&full(drive, below))) {
        return Some(Refusal::Protected);
    }
    (below.len() == 3).then_some(Refusal::MainFolder)
}

/// A thing of the last scan, picked by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    /// The full Windows path, `D:\Films\old.mkv`.
    pub path: String,
    pub is_folder: bool,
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
    use std::os::windows::process::CommandExt;
    // The whole path, so no other `explorer.exe` can be taken for it. A quote cannot be in a name.
    let Some(windows) = std::env::var_os("SystemRoot") else {
        return false;
    };
    std::process::Command::new(Path::new(&windows).join("explorer.exe"))
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .is_ok()
}

fn full(drive: &str, below: &[String]) -> String {
    format!("{drive}\\{}", below.join("\\"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::{below_drive, classify};

    const ME: Option<&str> = Some(r"C:\Users\a");

    fn ask(path: &str, is_folder: bool) -> Option<Refusal> {
        let below = below_drive(path);
        refusal(&path[..2], &below, classify(&below, is_folder), None, ME)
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
        let below = below_drive(r"C:\Users\a\Videos\film.mp4");
        let class = classify(&below, false);
        assert_eq!(refusal("C:", &below, class, None, None), Some(OtherProfile));
        assert_eq!(refusal("", &below, class, None, ME), Some(Protected));
    }

    #[test]
    fn a_folder_with_a_game_library_stays() {
        let empty = |name: &str, folders| FolderNode {
            name: name.to_owned(),
            bytes: 0,
            in_cloud: 0,
            file_count: 0,
            folder_count: 0,
            unreadable: false,
            files: vec![],
            folders,
        };
        let library = empty("SteamLibrary", vec![empty("steamapps", vec![])]);
        let below = below_drive(r"D:\SteamLibrary");
        let class = classify(&below, true);
        assert_eq!(
            refusal("D:", &below, class, Some(&library), ME),
            Some(Refusal::Game)
        );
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
