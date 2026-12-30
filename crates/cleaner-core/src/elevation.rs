//! Administrator rights: whether the program has them, and starting it again with them.

/// Why the program did not start again with administrator rights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelaunchError {
    /// The person said no in Windows' own question.
    Declined,
    /// Windows could not start it.
    Failed,
}

/// Whether this process runs with administrator rights. Always `false` outside Windows.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        win::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Whether this program runs as the person signed in to Windows. Not so when a standard account
/// got administrator rights by typing another account's password: the program then runs as that
/// other account, with its profile and its own Recycle Bin. Unknown counts as no. Always `true`
/// outside Windows.
pub fn runs_as_signed_in_person() -> bool {
    #[cfg(windows)]
    {
        win::runs_as_signed_in_person()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// How a copy started by [`relaunch_elevated`] is told which drive to scan: `--scan=C`.
const SCAN: &str = "--scan=";

/// The drive this copy was started to scan, `C:\\`; `None` when the person opened the program.
pub fn drive_to_scan(args: impl Iterator<Item = String>) -> Option<String> {
    args.filter_map(|arg| arg.strip_prefix(SCAN).and_then(root_of))
        .next()
}

/// `C:\\` for text that begins with a drive's letter.
fn root_of(text: &str) -> Option<String> {
    let letter = text.chars().next().filter(char::is_ascii_alphabetic)?;
    Some(format!("{}:\\", letter.to_ascii_uppercase()))
}

/// Starts this program again with administrator rights, to scan the drive `root` at once; Windows asks the
/// person first. On `Ok` the new copy is starting and this one should close.
pub fn relaunch_elevated(root: &str) -> Result<(), RelaunchError> {
    let root = root_of(root).ok_or(RelaunchError::Failed)?;
    let args = format!("{SCAN}{}", &root[..1]);
    #[cfg(windows)]
    {
        win::relaunch_elevated(&args)
    }
    #[cfg(not(windows))]
    {
        let _ = args;
        Err(RelaunchError::Failed)
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use super::RelaunchError;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSFreeMemory, WTSQuerySessionInformationW,
        WTSUserName,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::System::WindowsProgramming::GetUserNameW;
    use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, PWSTR, w};

    pub(super) fn is_elevated() -> bool {
        let mut token = HANDLE::default();
        // SAFETY: the pseudo-handle of this process needs no closing; `token` is a valid out pointer.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut written = 0u32;
        // SAFETY: the buffer is a TOKEN_ELEVATION of the size passed, as TokenElevation asks.
        let asked = unsafe {
            GetTokenInformation(
                token,
                TokenElevation,
                Some((&raw mut elevation).cast()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut written,
            )
        };
        // SAFETY: `token` was opened above and is closed once. A failed close changes nothing here.
        let _ = unsafe { CloseHandle(token) };
        asked.is_ok() && elevation.TokenIsElevated != 0
    }

    pub(super) fn runs_as_signed_in_person() -> bool {
        match (own_name(), session_name()) {
            (Some(own), Some(signed_in)) => {
                !own.is_empty() && own.to_lowercase() == signed_in.to_lowercase()
            }
            _ => false,
        }
    }

    /// The account this process runs as.
    fn own_name() -> Option<String> {
        let mut buffer = [0u16; 257];
        let mut length = buffer.len() as u32;
        // SAFETY: the buffer is ours and the call is given its length in characters.
        unsafe { GetUserNameW(Some(PWSTR(buffer.as_mut_ptr())), &mut length) }.ok()?;
        // The length counts the closing NUL.
        let used = (length as usize).saturating_sub(1).min(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..used]))
    }

    /// The account signed in to the Windows session this process belongs to.
    fn session_name() -> Option<String> {
        let mut text = PWSTR::null();
        let mut bytes = 0u32;
        // SAFETY: out pointers are ours; the buffer Windows gives back is freed below, once.
        unsafe {
            WTSQuerySessionInformationW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                WTS_CURRENT_SESSION,
                WTSUserName,
                &mut text,
                &mut bytes,
            )
        }
        .ok()?;
        // SAFETY: on success `text` is a NUL-terminated string from Windows.
        let name = unsafe { text.to_string() }.ok();
        // SAFETY: `text` came from WTSQuerySessionInformationW and is freed once.
        unsafe { WTSFreeMemory(text.as_ptr().cast()) };
        name
    }

    pub(super) fn relaunch_elevated(args: &str) -> Result<(), RelaunchError> {
        let exe = std::env::current_exe().map_err(|_| RelaunchError::Failed)?;
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(once(0)).collect();
        let args: Vec<u16> = args.encode_utf16().chain(once(0)).collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: `info` is filled as ShellExecuteExW needs, and `file` and `args` outlive the call.
        match unsafe { ShellExecuteExW(&mut info) } {
            Ok(()) => Ok(()),
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => {
                Err(RelaunchError::Declined)
            }
            Err(_) => Err(RelaunchError::Failed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn has_no_rights_to_ask_for_outside_windows() {
        assert!(!is_elevated());
        assert_eq!(relaunch_elevated(r"C:\"), Err(RelaunchError::Failed));
    }

    #[test]
    fn the_new_copy_knows_what_to_scan() {
        let started = |args: &[&str]| drive_to_scan(args.iter().map(|arg| arg.to_string()));
        assert_eq!(
            started(&["cleaner.exe", "--scan=d"]).as_deref(),
            Some("D:\\")
        );
        assert_eq!(started(&["cleaner.exe"]), None);
        assert_eq!(started(&["cleaner.exe", "--scan=", "--scan=1"]), None);
    }

    #[cfg(windows)]
    #[test]
    fn answers_whether_it_has_rights() {
        // CI's Windows runner is elevated; a developer's shell may not be. Either answer is fine here,
        // the call just must not fail.
        let _ = is_elevated();
    }
}
