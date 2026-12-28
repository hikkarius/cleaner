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

/// Starts this program again with administrator rights; Windows asks the person first. On `Ok` the
/// new copy is starting and this one should close.
pub fn relaunch_elevated() -> Result<(), RelaunchError> {
    #[cfg(windows)]
    {
        win::relaunch_elevated()
    }
    #[cfg(not(windows))]
    {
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
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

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

    pub(super) fn relaunch_elevated() -> Result<(), RelaunchError> {
        let exe = std::env::current_exe().map_err(|_| RelaunchError::Failed)?;
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(once(0)).collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: `info` is filled as ShellExecuteExW needs, and `file` outlives the call.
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
        assert_eq!(relaunch_elevated(), Err(RelaunchError::Failed));
    }

    #[cfg(windows)]
    #[test]
    fn answers_whether_it_has_rights() {
        // CI's Windows runner is elevated; a developer's shell may not be. Either answer is fine here,
        // the call just must not fail.
        let _ = is_elevated();
    }
}
