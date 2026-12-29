//! What this computer still uses outside the places everyone knows (`Windows`, `Program Files`).
//!
//! A program can live anywhere: `D:\Tools\App`, `C:\Python313`, a folder unpacked by hand. Windows
//! knows most of them, so this asks it: the list of installed programs, services, what starts with
//! Windows, the search path, WSL and the shortcuts of the Start menu and the desktop. It also asks
//! where the person's main folders and OneDrive really are, for they can be moved to another drive.
//! Only reads. What cannot be read is missing here, and [`crate::pick`] looks at the files too.

#[cfg(any(windows, test))]
use crate::classify::below_drive;

/// The places in use, as lowercase full paths without a trailing `\`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InUse {
    /// Folders of programs, and programs that lie loose in a shared folder such as Downloads.
    programs: Vec<String>,
    /// Documents, Desktop and the like, wherever they were moved.
    mains: Vec<String>,
    /// The desktop, one of them.
    desktop: Option<String>,
    /// Folders kept in OneDrive.
    clouds: Vec<String>,
}

/// Folders too wide to belong to one program: a program found straight in one stands for itself.
#[cfg(any(windows, test))]
const SHARED: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "users",
];

impl InUse {
    /// Asks this computer. Empty outside Windows.
    pub fn gather() -> InUse {
        #[cfg(windows)]
        {
            let mut found = InUse::default();
            for command in win::commands() {
                found.add_program(&command);
            }
            for folder in win::program_folders() {
                found.add_folder(&folder);
            }
            found.mains = win::main_folders().iter().filter_map(|p| tidy(p)).collect();
            found.desktop = win::desktop().and_then(|p| tidy(&p));
            found.clouds = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
                .iter()
                .filter_map(|name| tidy(&std::env::var(name).ok()?))
                .collect();
            found.programs.sort_unstable();
            found.programs.dedup();
            found
        }
        #[cfg(not(windows))]
        {
            InUse::default()
        }
    }

    /// Adds the program a command line starts, such as `"D:\App\app.exe" --quiet`, with its folder.
    #[cfg(any(windows, test))]
    pub(crate) fn add_program(&mut self, command: &str) {
        let Some(file) = program_of(command) else {
            return;
        };
        match file.rsplit_once('\\') {
            Some((folder, _)) if !is_shared(folder) => self.programs.push(folder.to_owned()),
            _ => self.programs.push(file),
        }
    }

    /// Adds a folder that belongs to a program.
    #[cfg(any(windows, test))]
    pub(crate) fn add_folder(&mut self, folder: &str) {
        if let Some(folder) = tidy(folder).filter(|f| !is_shared(f)) {
            self.programs.push(folder);
        }
    }

    #[cfg(test)]
    pub(crate) fn add_main(&mut self, folder: &str) {
        self.mains.extend(tidy(folder));
    }

    #[cfg(test)]
    pub(crate) fn set_desktop(&mut self, folder: &str) {
        self.add_main(folder);
        self.desktop = tidy(folder);
    }

    #[cfg(test)]
    pub(crate) fn add_cloud(&mut self, folder: &str) {
        self.clouds.extend(tidy(folder));
    }

    /// Whether `path` is a program in use or lies in its folder.
    pub fn is_program(&self, path: &str) -> bool {
        inside_any(&self.programs, path)
    }

    /// Whether a program in use lies somewhere in the folder at `path`.
    pub fn holds_program(&self, path: &str) -> bool {
        holds_any(&self.programs, path)
    }

    /// Whether the folder at `path` is one of the main folders, or one lies in it.
    pub fn holds_main(&self, path: &str) -> bool {
        holds_any(&self.mains, path)
    }

    /// Where the person's own files lie, as lowercase full paths: the main folders but Downloads, and
    /// the top of OneDrive.
    pub(crate) fn homes(&self) -> Vec<String> {
        let own = |path: &&String| {
            !path.split('\\').any(|name| name == "appdata") && !path.ends_with("\\downloads")
        };
        let mains = self.mains.iter().filter(own);
        mains.chain(&self.clouds).cloned().collect()
    }

    /// Whether `path` is the desktop.
    pub(crate) fn is_desktop(&self, path: &str) -> bool {
        let known = self.desktop.as_deref();
        known.is_some_and(|desktop| desktop == path.to_lowercase())
    }

    /// Whether `path` is in OneDrive, or OneDrive is in it.
    pub fn touches_cloud(&self, path: &str) -> bool {
        inside_any(&self.clouds, path) || holds_any(&self.clouds, path)
    }
}

/// Whether `path` is `place` or lies in it; `place` is lowercase already.
fn is_inside(path: &str, place: &str) -> bool {
    path.strip_prefix(place)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

fn inside_any(places: &[String], path: &str) -> bool {
    let path = path.to_lowercase();
    places.iter().any(|place| is_inside(&path, place))
}

fn holds_any(places: &[String], path: &str) -> bool {
    let path = path.to_lowercase();
    places.iter().any(|place| is_inside(place, &path))
}

/// `D:\Tools\App\` as `d:\tools\app`; `None` for anything but a folder or file on a lettered drive.
#[cfg(any(windows, test))]
fn tidy(path: &str) -> Option<String> {
    let path = path.trim().trim_matches('"').replace('/', "\\");
    let path = path.trim_start_matches(r"\??\").trim_start_matches(r"\\?\");
    let lettered =
        matches!(path.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic());
    let path = path.trim_end_matches('\\');
    (lettered && path.len() > 2).then(|| path.to_lowercase())
}

/// Whether many things share the folder: the top of a drive, a place of Windows, a profile or one of
/// its main folders (`AppData` goes deeper: `AppData\Local\Programs` is shared too).
#[cfg(any(windows, test))]
fn is_shared(folder: &str) -> bool {
    let below = below_drive(folder);
    let Some(top) = below.first() else {
        return true;
    };
    if top == "users" {
        let in_appdata = below.get(2).is_some_and(|name| name == "appdata");
        let desktop_in_cloud = below
            .get(2)
            .is_some_and(|name| name.starts_with("onedrive"));
        return below.len() <= if in_appdata || desktop_in_cloud { 4 } else { 3 };
    }
    below.len() == 1 && SHARED.contains(&top.as_str())
}

/// The program file a command line starts, tidied: up to the first `.exe`, `.dll` and so on, for a
/// path with spaces is often written without quotes.
#[cfg(any(windows, test))]
fn program_of(command: &str) -> Option<String> {
    const ENDS: &[&str] = &[
        ".exe", ".dll", ".sys", ".com", ".bat", ".cmd", ".scr", ".ico",
    ];
    let command = tidy(command)?;
    ENDS.iter()
        .filter_map(|end| {
            command.match_indices(end).find_map(|(at, _)| {
                let after = at + end.len();
                // `app.example\run.exe` does not end at `.ex`; a name ends here only if nothing of it follows.
                let ends = command[after..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphanumeric() && c != '\\' && c != '.');
                ends.then_some(after)
            })
        })
        .min()
        .map(|end| command[..end].to_owned())
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use crate::opened::link_target;
    use std::path::{Path, PathBuf};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        REG_SAM_FLAGS, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW,
        RegOpenKeyExW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const APP_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
    const WSL: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    const SHELL_FOLDERS: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";

    /// The three places programs register in: for everyone (64 and 32 bits) and for this person.
    const HIVES: [(HKEY, REG_SAM_FLAGS); 3] = [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, REG_SAM_FLAGS(0)),
    ];

    /// An open registry key, closed when dropped.
    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the key was opened by `Key::open` and is closed once.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    impl Key {
        fn open(parent: HKEY, path: &str, view: REG_SAM_FLAGS) -> Option<Key> {
            let mut key = HKEY::default();
            // SAFETY: `path` is a null-ended string and `key` a valid place for the answer.
            let opened = unsafe {
                RegOpenKeyExW(
                    parent,
                    &HSTRING::from(path),
                    None,
                    KEY_READ | view,
                    &mut key,
                )
            };
            opened.is_ok().then_some(Key(key))
        }

        /// The text of a value (`""` for the key's own), with `%NAMES%` filled in.
        fn text(&self, name: &str) -> Option<String> {
            let name = HSTRING::from(name);
            let mut size = 0u32;
            // SAFETY: with no buffer it only measures, in bytes.
            unsafe {
                RegGetValueW(
                    self.0,
                    PCWSTR::null(),
                    &name,
                    RRF_RT_REG_SZ,
                    None,
                    None,
                    Some(&mut size),
                )
            }
            .ok()
            .ok()?;
            // Filling in the names can need more than was measured.
            let mut wide = vec![0u16; size as usize / 2 + 512];
            let mut size = u32::try_from(wide.len() * 2).ok()?;
            // SAFETY: `wide` holds `size` bytes.
            unsafe {
                RegGetValueW(
                    self.0,
                    PCWSTR::null(),
                    &name,
                    RRF_RT_REG_SZ,
                    None,
                    Some(wide.as_mut_ptr().cast()),
                    Some(&mut size),
                )
            }
            .ok()
            .ok()?;
            let end = wide
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(wide.len());
            Some(String::from_utf16_lossy(&wide[..end]))
        }

        fn names(&self, read: impl Fn(HKEY, u32, PWSTR, &mut u32) -> bool) -> Vec<String> {
            let mut names = Vec::new();
            // Longer than any key (255) or value name (16383) can be.
            let mut wide = vec![0u16; 16_384];
            for index in 0.. {
                let mut len = wide.len() as u32;
                if !read(self.0, index, PWSTR(wide.as_mut_ptr()), &mut len) {
                    break;
                }
                names.push(String::from_utf16_lossy(&wide[..len as usize]));
            }
            names
        }

        fn keys(&self) -> Vec<Key> {
            self.names(|key, index, name, len| {
                // SAFETY: `name` has room for `len` units.
                unsafe { RegEnumKeyExW(key, index, Some(name), len, None, None, None, None) }
                    .is_ok()
            })
            .iter()
            .filter_map(|name| Key::open(self.0, name, REG_SAM_FLAGS(0)))
            .collect()
        }

        fn values(&self) -> Vec<String> {
            self.names(|key, index, name, len| {
                let kind: Option<*mut u32> = None;
                // SAFETY: `name` has room for `len` units.
                unsafe { RegEnumValueW(key, index, Some(name), len, None, kind, None, None) }
                    .is_ok()
            })
            .iter()
            .filter_map(|name| self.text(name))
            .collect()
        }
    }

    fn subkeys(path: &str) -> Vec<Key> {
        HIVES
            .iter()
            .filter_map(|&(hive, view)| Key::open(hive, path, view))
            .flat_map(|key| key.keys())
            .collect()
    }

    /// Command lines and files of programs that Windows knows.
    pub(super) fn commands() -> Vec<String> {
        let mut found = Vec::new();
        for program in subkeys(UNINSTALL) {
            found.extend(
                ["DisplayIcon", "UninstallString"]
                    .iter()
                    .filter_map(|v| program.text(v)),
            );
        }
        found.extend(subkeys(APP_PATHS).iter().filter_map(|key| key.text("")));
        found.extend(
            subkeys(SERVICES)
                .iter()
                .filter_map(|key| key.text("ImagePath")),
        );
        for (hive, view) in HIVES {
            found.extend(Key::open(hive, RUN, view).iter().flat_map(Key::values));
        }
        found.extend(shortcuts());
        found
    }

    /// Folders that belong to programs: where they were installed, the search path, WSL.
    pub(super) fn program_folders() -> Vec<String> {
        let mut found: Vec<String> = subkeys(UNINSTALL)
            .iter()
            .filter_map(|key| key.text("InstallLocation"))
            .collect();
        found.extend(subkeys(WSL).iter().filter_map(|key| key.text("BasePath")));
        if let Some(path) = std::env::var_os("PATH") {
            found.extend(std::env::split_paths(&path).map(|p| p.to_string_lossy().into_owned()));
        }
        found
    }

    /// Documents, Desktop, Downloads and the rest, where they are now.
    pub(super) fn main_folders() -> Vec<String> {
        Key::open(HKEY_CURRENT_USER, SHELL_FOLDERS, REG_SAM_FLAGS(0))
            .map(|key| key.values())
            .unwrap_or_default()
    }

    /// Where the desktop is now.
    pub(super) fn desktop() -> Option<String> {
        Key::open(HKEY_CURRENT_USER, SHELL_FOLDERS, REG_SAM_FLAGS(0))
            .and_then(|key| key.text("Desktop"))
    }

    /// The programs that shortcuts in the Start menu, on the desktop and on the taskbar point to.
    fn shortcuts() -> Vec<String> {
        let from =
            |name: &str, below: &str| Some(PathBuf::from(std::env::var_os(name)?).join(below));
        let mut folders: Vec<PathBuf> = [
            from("ProgramData", r"Microsoft\Windows\Start Menu"),
            from("APPDATA", r"Microsoft\Windows\Start Menu"),
            from("APPDATA", r"Microsoft\Internet Explorer\Quick Launch"),
            from("PUBLIC", "Desktop"),
        ]
        .into_iter()
        .flatten()
        .collect();
        folders.extend(desktop().map(PathBuf::from));
        let mut found = Vec::new();
        for folder in folders {
            read_shortcuts(&folder, 6, &mut found);
        }
        found
    }

    fn read_shortcuts(folder: &Path, depth: usize, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder && depth > 0 {
                read_shortcuts(&path, depth - 1, found);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && let Ok(bytes) = std::fs::read(&path)
            {
                found.extend(link_target(&bytes));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_in_a_command_line() {
        for (command, file) in [
            (
                r#""D:\Tools\My App\app.exe" --quiet"#,
                r"d:\tools\my app\app.exe",
            ),
            (
                r"D:\Tools\My App\app.exe -x C:\y.exe",
                r"d:\tools\my app\app.exe",
            ),
            (r"D:\App\app.exe,0", r"d:\app\app.exe"),
            (r"\??\C:\Drivers\x.sys", r"c:\drivers\x.sys"),
            (r"D:\my.exe.files\run.exe", r"d:\my.exe.files\run.exe"),
            ("D:/App/run.cmd", r"d:\app\run.cmd"),
        ] {
            assert_eq!(program_of(command).as_deref(), Some(file), "{command}");
        }
        for command in [
            "MsiExec.exe /X{1-2}",
            r"\\server\x\app.exe",
            r"D:\readme.txt",
            "",
        ] {
            assert_eq!(program_of(command), None, "{command}");
        }
    }

    #[test]
    fn knows_a_program_by_its_folder() {
        let mut in_use = InUse::default();
        in_use.add_program(r"D:\Tools\App\bin\app.exe");
        in_use.add_folder(r"C:\Python313\");
        assert!(in_use.is_program(r"D:\Tools\App\BIN\lib\x.dll"));
        assert!(in_use.is_program(r"C:\Python313"));
        assert!(!in_use.is_program(r"C:\Python3131"));
        assert!(!in_use.is_program(r"D:\Tools"));
        assert!(in_use.holds_program(r"D:\Tools"));
        assert!(!in_use.holds_program(r"D:\Tool"));
    }

    #[test]
    fn a_program_in_a_shared_folder_stands_for_itself() {
        let mut in_use = InUse::default();
        in_use.add_program(r"C:\Users\a\Downloads\tool.exe");
        in_use.add_program(r"D:\run.exe");
        in_use.add_folder(r"C:\Windows");
        in_use.add_folder(r"D:\");
        assert!(in_use.is_program(r"C:\Users\a\Downloads\tool.exe"));
        assert!(!in_use.is_program(r"C:\Users\a\Downloads\film.mp4"));
        assert!(in_use.is_program(r"D:\run.exe"));
        assert!(!in_use.is_program(r"D:\Films"));
        assert!(!in_use.is_program(r"C:\Windows\x"));
    }

    #[test]
    fn main_folders_and_onedrive_hold_wherever_they_are() {
        let mut in_use = InUse::default();
        in_use.add_main(r"D:\Mine\Documents");
        in_use.add_cloud(r"D:\OneDrive");
        assert!(in_use.holds_main(r"D:\Mine") && in_use.holds_main(r"D:\Mine\Documents"));
        assert!(!in_use.holds_main(r"D:\Mine\Documents\old"));
        assert!(in_use.touches_cloud(r"D:\OneDrive\x.docx"));
        assert!(!in_use.touches_cloud(r"D:\OneDrive2"));
    }

    /// On Windows itself: programs are found and nothing wide is taken for one.
    #[cfg(windows)]
    #[test]
    fn asks_this_computer() {
        let in_use = InUse::gather();
        assert!(!in_use.programs.is_empty());
        assert!(!in_use.mains.is_empty());
        for wide in [r"C:\", r"C:\Users", r"C:\Windows", r"C:\Program Files"] {
            assert!(!in_use.is_program(wide), "{wide}: {in_use:?}");
        }
    }
}
