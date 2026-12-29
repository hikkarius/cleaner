//! What Windows updates leave behind in the component store (`C:\Windows\WinSxS`).
//!
//! Only Windows itself may touch that folder, so this asks its own tool, DISM, how much there is and
//! lets it clean up. Both need administrator rights. Nothing here goes to the Recycle Bin: after a
//! clean-up Windows can't go back to the older versions.

use serde::Serialize;

/// The component store, as DISM describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Store {
    /// What it really takes, without the files it shares with Windows counted twice.
    pub bytes: u64,
    /// Older versions of updated parts, switched-off features and temporary data: the most a clean-up
    /// could free.
    pub old_bytes: u64,
    /// Whether Windows itself advises a clean-up.
    pub recommended: bool,
}

/// Why DISM did not do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    NoRights,
    /// An update waits for a restart; until then Windows does not let the store be cleaned.
    Restart,
    Failed,
}

impl Failure {
    /// What DISM's exit code means; `None` when it went well.
    #[cfg(any(windows, test))]
    fn of(code: Option<i32>) -> Option<Failure> {
        const RESTART_LATER: i32 = 3010;
        const NEEDS_RIGHTS: i32 = 740;
        const PENDING: i32 = 0x800F_0806_u32 as i32;
        match code {
            Some(0 | RESTART_LATER) => None,
            Some(NEEDS_RIGHTS) => Some(Failure::NoRights),
            Some(PENDING) => Some(Failure::Restart),
            _ => Some(Failure::Failed),
        }
    }
}

/// Reads the answer of `/AnalyzeComponentStore`, asked for in English.
#[cfg(any(windows, test))]
fn parse(answer: &str) -> Option<Store> {
    let value = |name: &str| {
        answer.lines().find_map(|line| {
            let (key, value) = line.split_once(" : ")?;
            (key.trim() == name).then(|| value.trim())
        })
    };
    Some(Store {
        bytes: size(value("Actual Size of Component Store")?)?,
        old_bytes: size(value("Backups and Disabled Features")?)?
            + size(value("Cache and Temporary Data")?)?,
        recommended: value("Component Store Cleanup Recommended")? == "Yes",
    })
}

/// `506.90 MB` in bytes.
#[cfg(any(windows, test))]
fn size(text: &str) -> Option<u64> {
    let (number, unit) = text.split_once(' ')?;
    let power = ["bytes", "KB", "MB", "GB", "TB"]
        .iter()
        .position(|u| u.eq_ignore_ascii_case(unit))?;
    let number: f64 = number.parse().ok()?;
    Some((number * 1024f64.powi(power as i32)) as u64)
}

/// The percent in a line of DISM's progress bar: `[=====   20.0%    ]`.
#[cfg(any(windows, test))]
fn percent(line: &str) -> Option<f64> {
    let (before, _) = line.split_once('%')?;
    before
        .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?
        .parse()
        .ok()
}

/// Asks Windows how much the store holds. Changes nothing; takes up to a few minutes.
#[cfg(windows)]
pub fn look() -> Result<Store, Failure> {
    let answer = dism::run("/AnalyzeComponentStore", &mut |_| ())?;
    parse(&answer).ok_or(Failure::Failed)
}

/// Lets Windows clean the store; takes from minutes to half an hour. Tells `heard` the percent done.
#[cfg(windows)]
pub fn clean(heard: &mut dyn FnMut(f64)) -> Result<(), Failure> {
    dism::run("/StartComponentCleanup", heard).map(|_| ())
}

#[cfg(windows)]
mod dism {
    use super::{Failure, percent};
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// Runs DISM on this Windows without a window of its own, and returns all it wrote.
    pub(super) fn run(what: &str, heard: &mut dyn FnMut(f64)) -> Result<String, Failure> {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // The whole path, so no other `dism.exe` can be taken for it.
        let windows = std::env::var_os("SystemRoot").ok_or(Failure::Failed)?;
        let mut child = Command::new(Path::new(&windows).join(r"System32\Dism.exe"))
            .args(["/English", "/Online", "/Cleanup-Image", what])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|_| Failure::Failed)?;
        let mut out = child.stdout.take().ok_or(Failure::Failed)?;
        let (mut all, mut line) = (String::new(), String::new());
        let mut buffer = [0u8; 1024];
        // Its progress comes on one line, drawn over with carriage returns.
        while let Ok(count @ 1..) = out.read(&mut buffer) {
            for byte in &buffer[..count] {
                match byte {
                    b'\r' | b'\n' => {
                        if let Some(done) = percent(&line) {
                            heard(done);
                        }
                        all.push_str(&line);
                        all.push('\n');
                        line.clear();
                    }
                    byte => line.push(char::from(*byte)),
                }
            }
        }
        all.push_str(&line);
        let status = child.wait().map_err(|_| Failure::Failed)?;
        match Failure::of(status.code()) {
            None => Ok(all),
            Some(failure) => Err(failure),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "\nDeployment Image Servicing and Management tool\nVersion: 10.0.26100.1\n\n\
        [===========================99.9%========================= ] \n\n\
        Component Store (WinSxS) information:\n\n\
        Windows Explorer Reported Size of Component Store : 14.98 GB\n\n\
        Actual Size of Component Store : 13.50 GB\n\n\
        \x20   Shared with Windows : 6.38 GB\n\
        \x20   Backups and Disabled Features : 512.00 MB\n\
        \x20   Cache and Temporary Data :  0 bytes\n\n\
        Date of Last Cleanup : 2026-12-01 10:11:12\n\n\
        Number of Reclaimable Packages : 2\n\
        Component Store Cleanup Recommended : Yes\n\nThe operation completed successfully.\n";

    #[test]
    fn reads_what_dism_says() {
        let store = parse(ANSWER).expect("reads");
        assert_eq!(store.bytes, 13_824 << 20);
        assert_eq!(store.old_bytes, 512 << 20);
        assert!(store.recommended);
        let calm = parse(&ANSWER.replace("Recommended : Yes", "Recommended : No"));
        assert!(!calm.expect("reads").recommended);
        assert_eq!(parse("Error: 87"), None);
    }

    #[test]
    fn reads_sizes_and_progress() {
        assert_eq!(size("279.52 KB"), Some(286_228));
        assert_eq!(size("0 bytes"), Some(0));
        assert_eq!(size("many MB"), None);
        assert_eq!(percent("[=====      20.0%          ] "), Some(20.0));
        assert_eq!(percent("[==========100.0%==========] "), Some(100.0));
        assert_eq!(percent("Version: 10.0"), None);
    }

    #[test]
    fn knows_why_it_failed() {
        assert_eq!(Failure::of(Some(0)), None);
        assert_eq!(Failure::of(Some(3010)), None);
        assert_eq!(Failure::of(Some(740)), Some(Failure::NoRights));
        assert_eq!(Failure::of(Some(-2_146_498_554)), Some(Failure::Restart));
        assert_eq!(Failure::of(Some(87)), Some(Failure::Failed));
        assert_eq!(Failure::of(None), Some(Failure::Failed));
    }
}
