//! The list of drives the window shows on the overview: letter, name, kind and how full it is.

use serde::Serialize;

/// What kind of drive Windows says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
    Optical,
    RamDisk,
    Unknown,
}

impl DriveKind {
    /// Maps a value returned by Win32 `GetDriveTypeW` (the documented `DRIVE_*` numbers).
    /// `None` for `DRIVE_NO_ROOT_DIR` (1): there is no drive at that path.
    pub fn from_win32(value: u32) -> Option<Self> {
        match value {
            1 => None,
            2 => Some(Self::Removable),
            3 => Some(Self::Fixed),
            4 => Some(Self::Network),
            5 => Some(Self::Optical),
            6 => Some(Self::RamDisk),
            _ => Some(Self::Unknown),
        }
    }
}

/// One drive as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Drive {
    /// Root path, such as `C:\`.
    pub root: String,
    /// The volume's name, empty when it has none.
    pub label: String,
    pub kind: DriveKind,
    /// Such as `NTFS`; empty when Windows does not say.
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
}

impl Drive {
    pub fn new(
        root: String,
        label: String,
        kind: DriveKind,
        file_system: String,
        total_bytes: u64,
        free_bytes: u64,
    ) -> Self {
        Self {
            root,
            label,
            kind,
            file_system,
            total_bytes,
            free_bytes,
            used_bytes: total_bytes.saturating_sub(free_bytes),
        }
    }
}

/// All drives with a root, in letter order. Empty outside Windows.
pub fn list_drives() -> Vec<Drive> {
    #[cfg(windows)]
    let mut drives = win32::list();
    #[cfg(not(windows))]
    let mut drives: Vec<Drive> = Vec::new();
    drives.sort_by(|a, b| a.root.cmp(&b.root));
    drives
}

/// Whether the drive at `root` (`C:\\`) is a fixed disk inside the computer, the only kind with a
/// Recycle Bin Windows always keeps. A letter made with `subst` for a folder is not: Windows says
/// "fixed" for it but keeps no Recycle Bin there. `false` outside Windows.
pub fn is_fixed(root: &str) -> bool {
    #[cfg(windows)]
    {
        win32::kind(root) == Some(DriveKind::Fixed) && !win32::is_subst(root)
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        false
    }
}

/// Splits the buffer of `GetLogicalDriveStringsW`: roots separated by NUL, ending with an empty one.
#[cfg(any(windows, test))]
fn split_drive_strings(buffer: &[u16]) -> Vec<String> {
    buffer
        .split(|&c| c == 0)
        .filter(|part| !part.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// Text from a NUL-terminated UTF-16 buffer.
#[cfg(any(windows, test))]
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

#[cfg(windows)]
#[allow(unsafe_code)] // Win32 calls. Every buffer is ours and lives through the call.
mod win32 {
    use super::{Drive, DriveKind, from_wide, split_drive_strings};
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
        QueryDosDeviceW,
    };
    use windows::core::PCWSTR;

    pub fn list() -> Vec<Drive> {
        roots().iter().filter_map(|root| describe(root)).collect()
    }

    /// Windows' kind of the drive at `root` (`C:\\`).
    pub fn kind(root: &str) -> Option<DriveKind> {
        let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `wide` is NUL-terminated and outlives the call.
        DriveKind::from_win32(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) })
    }

    /// Whether the letter of `root` is a `subst` of a folder: its device then reads `\??\C:\…`
    /// instead of a disk's `\Device\HarddiskVolume…`. Unknown counts as yes.
    pub fn is_subst(root: &str) -> bool {
        let Some(letter) = root.get(..2) else {
            return true;
        };
        let wide: Vec<u16> = letter.encode_utf16().chain(Some(0)).collect();
        let mut target = vec![0u16; 1024];
        // SAFETY: `wide` is NUL-terminated, `target` is valid and the call is given its length.
        let written = unsafe { QueryDosDeviceW(PCWSTR(wide.as_ptr()), Some(&mut target)) } as usize;
        if written == 0 {
            return true;
        }
        let first = target[..written.min(target.len())]
            .split(|&c| c == 0)
            .next()
            .unwrap_or(&[]);
        String::from_utf16_lossy(first).starts_with(r"\??\")
    }

    fn roots() -> Vec<String> {
        // SAFETY: with no buffer the call only returns the length it needs.
        let needed = unsafe { GetLogicalDriveStringsW(None) } as usize;
        if needed == 0 {
            return Vec::new();
        }
        let mut buffer = vec![0u16; needed + 1];
        // SAFETY: the buffer is valid and the call is given its length.
        let written = unsafe { GetLogicalDriveStringsW(Some(&mut buffer)) } as usize;
        if written == 0 || written > buffer.len() {
            return Vec::new();
        }
        split_drive_strings(&buffer[..written])
    }

    fn describe(root: &str) -> Option<Drive> {
        let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
        let path = PCWSTR(wide.as_ptr());

        // SAFETY: `path` is NUL-terminated and `wide` outlives the call.
        let kind = DriveKind::from_win32(unsafe { GetDriveTypeW(path) })?;

        let (mut total, mut free) = (0u64, 0u64);
        // SAFETY: as above; the two counters are ours. An empty card reader or DVD drive fails here and is skipped.
        // Free and total are both counted for the current user, as Explorer shows them (they differ under quotas).
        unsafe { GetDiskFreeSpaceExW(path, Some(&raw mut free), Some(&raw mut total), None) }
            .ok()?;

        let mut name = [0u16; 261];
        let mut file_system = [0u16; 261];
        // SAFETY: as above; both buffers are ours and sized as Win32 asks (MAX_PATH + 1).
        let named = unsafe {
            GetVolumeInformationW(
                path,
                Some(&mut name),
                None,
                None,
                None,
                Some(&mut file_system),
            )
        }
        .is_ok();

        let (label, file_system) = if named {
            (from_wide(&name), from_wide(&file_system))
        } else {
            (String::new(), String::new())
        };
        Some(Drive::new(
            root.to_owned(),
            label,
            kind,
            file_system,
            total,
            free,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn maps_win32_drive_types() {
        assert_eq!(DriveKind::from_win32(1), None);
        assert_eq!(DriveKind::from_win32(2), Some(DriveKind::Removable));
        assert_eq!(DriveKind::from_win32(3), Some(DriveKind::Fixed));
        assert_eq!(DriveKind::from_win32(4), Some(DriveKind::Network));
        assert_eq!(DriveKind::from_win32(5), Some(DriveKind::Optical));
        assert_eq!(DriveKind::from_win32(6), Some(DriveKind::RamDisk));
        assert_eq!(DriveKind::from_win32(0), Some(DriveKind::Unknown));
        assert_eq!(DriveKind::from_win32(99), Some(DriveKind::Unknown));
    }

    #[test]
    fn used_is_total_minus_free_and_never_negative() {
        let drive = Drive::new(
            "C:\\".into(),
            String::new(),
            DriveKind::Fixed,
            "NTFS".into(),
            100,
            30,
        );
        assert_eq!(drive.used_bytes, 70);
        let odd = Drive::new(
            "D:\\".into(),
            String::new(),
            DriveKind::Fixed,
            String::new(),
            10,
            20,
        );
        assert_eq!(odd.used_bytes, 0);
    }

    #[test]
    fn splits_the_drive_strings_buffer() {
        assert_eq!(
            split_drive_strings(&wide("C:\\\0D:\\\0\0")),
            vec!["C:\\", "D:\\"]
        );
        assert!(split_drive_strings(&[]).is_empty());
    }

    #[test]
    fn reads_text_up_to_the_first_nul() {
        assert_eq!(from_wide(&wide("Система\0rest")), "Система");
        assert_eq!(from_wide(&wide("NTFS")), "NTFS");
    }

    #[test]
    fn serializes_kind_in_snake_case() {
        let drive = Drive::new(
            "C:\\".into(),
            "Система".into(),
            DriveKind::RamDisk,
            "NTFS".into(),
            2,
            1,
        );
        let json = serde_json::to_value(drive).expect("serializes");
        assert_eq!(json["kind"], "ram_disk");
        assert_eq!(json["used_bytes"], 1);
    }

    #[test]
    fn lists_nothing_outside_windows() {
        if cfg!(not(windows)) {
            assert!(list_drives().is_empty());
        }
    }
}
