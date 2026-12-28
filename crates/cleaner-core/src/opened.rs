//! "When was this last opened", as well as Windows lets anyone tell, with where the answer came from.
//!
//! Windows keeps no exact record of opening a file, so this gathers three hints:
//! - the Recent folder: a shortcut for each document opened through Explorer and most programs; the
//!   shortcut changes when the document is opened again;
//! - Prefetch: a file per program that Windows updates when the program starts (readable only with
//!   administrator rights);
//! - the file's NTFS last access time, but only when Windows keeps it up to date on this computer.
//!
//! The newest hint wins. With none, the window shows only when the file last changed.

use serde::Serialize;
use std::collections::HashMap;
#[cfg(any(windows, test))]
use std::path::Path;

/// Where a "last opened" date came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A shortcut in the Recent folder.
    Recent,
    /// A program's Prefetch file.
    Prefetch,
    /// The file's NTFS last access time.
    Access,
}

/// When something was last opened, in seconds since 1970 (UTC), and how that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Opened {
    pub at: u64,
    pub source: Source,
}

/// The hints gathered from this computer once per scan.
#[derive(Debug, Default)]
pub struct History {
    /// Lowercase full path (`c:\users\…`) → when its Recent shortcut last changed.
    recent: HashMap<String, u64>,
    /// Lowercase program file name (`chrome.exe`) → its last start.
    programs: HashMap<String, u64>,
    /// Whether NTFS last access times are kept up to date here.
    access_times: bool,
}

impl History {
    /// Reads the hints of this computer: the current user's Recent folder, Prefetch and the last
    /// access setting. Anything that cannot be read is simply missing. Empty outside Windows.
    pub fn gather() -> History {
        #[cfg(windows)]
        {
            let mut history = History::default();
            if let Some(appdata) = std::env::var_os("APPDATA") {
                let recent = Path::new(&appdata).join(r"Microsoft\Windows\Recent");
                history.read_recent(&recent);
            }
            if let Some(windows) = std::env::var_os("SystemRoot") {
                history.read_prefetch(&Path::new(&windows).join("Prefetch"));
            }
            history.access_times = win::access_times_kept();
            history
        }
        #[cfg(not(windows))]
        {
            History::default()
        }
    }

    /// Adds the shortcuts in `folder` (the Recent folder): each one's target and when it changed.
    #[cfg(any(windows, test))]
    fn read_recent(&mut self, folder: &Path) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_link = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            if !is_link {
                continue;
            }
            let (Ok(bytes), Some(changed)) = (std::fs::read(&path), modified(&path)) else {
                continue;
            };
            if let Some(target) = link_target(&bytes) {
                newest(&mut self.recent, target.to_lowercase(), changed);
            }
        }
    }

    /// Adds the programs in `folder` (`C:\Windows\Prefetch`): `CHROME.EXE-1A2B3C4D.pf` changed when
    /// chrome.exe last started.
    #[cfg(any(windows, test))]
    fn read_prefetch(&mut self, folder: &Path) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let (Some(program), Some(changed)) =
                (prefetch_program(&name), modified(&entry.path()))
            {
                newest(&mut self.programs, program, changed);
            }
        }
    }

    /// When the file at `path` (a full path such as `C:\Users\a\b.docx`) was last opened, if any
    /// hint says so. `accessed` is its NTFS last access time.
    pub fn for_file(&self, path: &str, accessed: Option<u64>) -> Option<Opened> {
        let key = path.to_lowercase();
        let recent = self.recent.get(&key).map(|&at| Opened {
            at,
            source: Source::Recent,
        });
        let name = key.rsplit('\\').next().unwrap_or_default();
        let started = name
            .ends_with(".exe")
            .then(|| self.programs.get(name))
            .flatten()
            .map(|&at| Opened {
                at,
                source: Source::Prefetch,
            });
        let access = accessed.filter(|_| self.access_times).map(|at| Opened {
            at,
            source: Source::Access,
        });
        [recent, started, access]
            .into_iter()
            .flatten()
            .max_by_key(|o| o.at)
    }

    /// The newest Recent shortcut to anything in the folder at `path` or to the folder itself.
    pub fn for_folder(&self, path: &str) -> Option<Opened> {
        let folder = path.trim_end_matches('\\').to_lowercase();
        let inside = format!("{folder}\\");
        self.recent
            .iter()
            .filter(|(target, _)| **target == folder || target.starts_with(&inside))
            .map(|(_, &at)| at)
            .max()
            .map(|at| Opened {
                at,
                source: Source::Recent,
            })
    }
}

#[cfg(any(windows, test))]
fn newest(map: &mut HashMap<String, u64>, key: String, at: u64) {
    let slot = map.entry(key).or_insert(at);
    *slot = (*slot).max(at);
}

#[cfg(any(windows, test))]
fn modified(path: &Path) -> Option<u64> {
    let time = std::fs::metadata(path).ok()?.modified().ok()?;
    time.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// `chrome.exe` from `CHROME.EXE-1A2B3C4D.pf`; `None` for anything else.
#[cfg(any(windows, test))]
fn prefetch_program(file_name: &str) -> Option<String> {
    let stem = file_name.strip_suffix(".pf")?;
    let (program, hash) = stem.rsplit_once('-')?;
    let is_hash = hash.len() == 8 && hash.chars().all(|c| c.is_ascii_hexdigit());
    (is_hash && program.to_lowercase().ends_with(".exe")).then(|| program.to_lowercase())
}

/// The local path a Windows shortcut (`.lnk`) points to, read from its LinkInfo as the
/// MS-SHLLINK format describes; `None` when it has none or the bytes are not a shortcut.
#[cfg(any(windows, test))]
fn link_target(bytes: &[u8]) -> Option<String> {
    const HEADER_SIZE: usize = 0x4C;
    const HAS_ID_LIST: u32 = 0x1;
    const HAS_LINK_INFO: u32 = 0x2;
    const HAS_LOCAL_PATH: u32 = 0x1;

    let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));

    if u32_at(0)? as usize != HEADER_SIZE {
        return None;
    }
    let flags = u32_at(0x14)?;
    if flags & HAS_LINK_INFO == 0 {
        return None;
    }
    let mut info = HEADER_SIZE;
    if flags & HAS_ID_LIST != 0 {
        info += 2 + usize::from(u16_at(info)?);
    }
    let info_size = u32_at(info)? as usize;
    let info_end = info.checked_add(info_size)?;
    let header = u32_at(info + 4)? as usize;
    let info_flags = u32_at(info + 8)?;
    if info_flags & HAS_LOCAL_PATH == 0 {
        return None;
    }
    let base = |offset: u32| {
        let at = info.checked_add(offset as usize)?;
        (at < info_end).then_some(at)
    };
    // The Unicode copy, when the shortcut has one, then the one in the system's code page.
    if header >= 0x24 {
        let at = base(u32_at(info + 28)?)?;
        let units: Vec<u16> = bytes
            .get(at..info_end)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|&unit| unit != 0)
            .collect();
        return String::from_utf16(&units).ok();
    }
    let at = base(u32_at(info + 16)?)?;
    let text: Vec<u8> = bytes
        .get(at..info_end)?
        .iter()
        .copied()
        .take_while(|&byte| byte != 0)
        .collect();
    decode_code_page(&text)
}

/// Text in the system's code page (Cyrillic folder names are in cp1251 on a Ukrainian Windows).
#[cfg(any(windows, test))]
fn decode_code_page(text: &[u8]) -> Option<String> {
    if text.is_ascii() {
        return String::from_utf8(text.to_vec()).ok();
    }
    #[cfg(windows)]
    {
        win::from_code_page(text)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use windows::Win32::Globalization::{
        CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    };
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    /// Whether Windows updates NTFS last access times. The setting's lowest bit means "updates are
    /// off" (values 1 and 3, also with the system-managed high bit). When it cannot be read, the
    /// times are not trusted.
    pub(super) fn access_times_kept() -> bool {
        let mut value = 0u32;
        let mut size = size_of::<u32>() as u32;
        // SAFETY: `value` is a DWORD buffer of `size` bytes, as RRF_RT_REG_DWORD asks.
        let read = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!(r"SYSTEM\CurrentControlSet\Control\FileSystem"),
                w!("NtfsDisableLastAccessUpdate"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&mut size),
            )
        };
        read.is_ok() && value & 1 == 0
    }

    pub(super) fn from_code_page(text: &[u8]) -> Option<String> {
        let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
        // SAFETY: the first call only measures; the second writes at most `len` units into `wide`.
        let len = unsafe { MultiByteToWideChar(CP_ACP, flags, text, None) };
        let mut wide = vec![0u16; usize::try_from(len).ok()?];
        let written = unsafe { MultiByteToWideChar(CP_ACP, flags, text, Some(&mut wide)) };
        wide.truncate(usize::try_from(written).ok()?);
        String::from_utf16(&wide).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal shortcut to `target`: header, an empty ID list and a LinkInfo with the local path,
    /// in Unicode when `unicode` is set, otherwise as single bytes.
    fn shortcut(target: &str, unicode: bool) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x4C];
        bytes[..4].copy_from_slice(&0x4Cu32.to_le_bytes());
        bytes[0x14..0x18].copy_from_slice(&0x3u32.to_le_bytes()); // ID list + link info
        bytes.extend_from_slice(&2u16.to_le_bytes()); // ID list of 2 bytes
        bytes.extend_from_slice(&[0, 0]);
        let header: u32 = if unicode { 0x24 } else { 0x1C };
        let mut path: Vec<u8> = if unicode {
            target.encode_utf16().flat_map(u16::to_le_bytes).collect()
        } else {
            target.as_bytes().to_vec()
        };
        path.extend_from_slice(if unicode { &[0, 0] } else { &[0] });
        let size = header + path.len() as u32;
        let mut info = Vec::new();
        info.extend_from_slice(&size.to_le_bytes());
        info.extend_from_slice(&header.to_le_bytes());
        info.extend_from_slice(&1u32.to_le_bytes()); // local path
        info.extend_from_slice(&0u32.to_le_bytes()); // volume id offset
        info.extend_from_slice(&(if unicode { 0 } else { header }).to_le_bytes());
        info.extend_from_slice(&0u32.to_le_bytes()); // network path
        info.extend_from_slice(&0u32.to_le_bytes()); // suffix
        if unicode {
            info.extend_from_slice(&header.to_le_bytes()); // Unicode local path
            info.extend_from_slice(&0u32.to_le_bytes()); // Unicode suffix
        }
        info.extend_from_slice(&path);
        bytes.extend_from_slice(&info);
        bytes
    }

    #[test]
    fn reads_where_a_shortcut_points() {
        let path = r"C:\Users\artur\Documents\plan.docx";
        assert_eq!(link_target(&shortcut(path, false)).as_deref(), Some(path));
        let cyrillic = r"C:\Users\Артур\Відео\кліп.mp4";
        assert_eq!(
            link_target(&shortcut(cyrillic, true)).as_deref(),
            Some(cyrillic)
        );
    }

    #[test]
    fn refuses_what_is_not_a_shortcut() {
        assert_eq!(link_target(b"not a shortcut"), None);
        assert_eq!(link_target(&[]), None);
        let mut cut = shortcut(r"C:\a.txt", false);
        cut.truncate(0x60);
        assert_eq!(link_target(&cut), None);
        // A shortcut with no LinkInfo (to a Control Panel item, say).
        let mut no_info = shortcut(r"C:\a.txt", false);
        no_info[0x14] = 0x1;
        assert_eq!(link_target(&no_info), None);
    }

    #[test]
    fn knows_a_program_from_its_prefetch_file() {
        assert_eq!(
            prefetch_program("CHROME.EXE-1A2B3C4D.pf").as_deref(),
            Some("chrome.exe")
        );
        assert_eq!(
            prefetch_program("MY-TOOL.EXE-0000ABCD.pf").as_deref(),
            Some("my-tool.exe")
        );
        assert_eq!(prefetch_program("Layout.ini"), None);
        assert_eq!(prefetch_program("AgGlFaultHistory.db"), None);
        assert_eq!(prefetch_program("NOTEPAD.EXE-XYZ.pf"), None);
    }

    fn sample() -> History {
        History {
            recent: HashMap::from([
                (r"c:\users\a\documents\plan.docx".to_owned(), 300),
                (r"c:\users\a\documents\old.docx".to_owned(), 100),
                (r"c:\users\a\videos".to_owned(), 250),
            ]),
            programs: HashMap::from([("code.exe".to_owned(), 500)]),
            access_times: false,
        }
    }

    #[test]
    fn the_newest_hint_wins_and_says_where_it_came_from() {
        let history = sample();
        let plan = history.for_file(r"C:\Users\a\Documents\Plan.docx", Some(900));
        // Access times are not kept here, so 900 is ignored.
        assert_eq!(
            plan,
            Some(Opened {
                at: 300,
                source: Source::Recent
            })
        );
        let code = history.for_file(r"C:\Program Files\VS Code\Code.exe", None);
        assert_eq!(
            code,
            Some(Opened {
                at: 500,
                source: Source::Prefetch
            })
        );
        assert_eq!(history.for_file(r"C:\Data\x.bin", Some(900)), None);

        let kept = History {
            access_times: true,
            ..sample()
        };
        assert_eq!(
            kept.for_file(r"C:\Users\a\Documents\plan.docx", Some(900)),
            Some(Opened {
                at: 900,
                source: Source::Access
            })
        );
    }

    #[test]
    fn a_folder_was_opened_when_anything_in_it_was() {
        let history = sample();
        let docs = history.for_folder(r"C:\Users\a\Documents\");
        assert_eq!(
            docs,
            Some(Opened {
                at: 300,
                source: Source::Recent
            })
        );
        assert_eq!(
            history.for_folder(r"C:\Users\a\Videos").map(|o| o.at),
            Some(250)
        );
        // `Documents2` is not inside `Documents`.
        assert_eq!(history.for_folder(r"C:\Users\a\Docu"), None);
    }

    #[test]
    fn reads_real_folders_and_skips_the_rest() {
        let recent = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            recent.path().join("plan.docx.lnk"),
            shortcut(r"C:\x\plan.docx", false),
        )
        .expect("write");
        std::fs::write(recent.path().join("broken.lnk"), b"junk").expect("write");
        std::fs::write(
            recent.path().join("notes.txt"),
            shortcut(r"C:\x\n.txt", false),
        )
        .expect("write");
        let prefetch = tempfile::tempdir().expect("temp dir");
        std::fs::write(prefetch.path().join("CODE.EXE-12345678.pf"), b"").expect("write");

        let mut history = History::default();
        history.read_recent(recent.path());
        history.read_prefetch(prefetch.path());
        history.read_recent(Path::new("/no/such/folder"));
        assert_eq!(history.recent.len(), 1);
        assert!(history.recent.contains_key(r"c:\x\plan.docx"));
        assert!(history.programs.contains_key("code.exe"));
    }

    #[test]
    fn serializes_for_the_window() {
        let json = serde_json::to_value(Opened {
            at: 5,
            source: Source::Prefetch,
        })
        .expect("json");
        assert_eq!(json["source"], "prefetch");
    }
}
