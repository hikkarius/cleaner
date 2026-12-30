//! Reading the Windows registry. Nothing here writes.
#![allow(unsafe_code)]

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    REG_SAM_FLAGS, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW,
    RegEnumValueW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// Windows' list of installed programs.
pub(crate) const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// The three places programs register in: for everyone (64 and 32 bits) and for this person.
pub(crate) const HIVES: [(HKEY, REG_SAM_FLAGS); 3] = [
    (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
    (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
    (HKEY_CURRENT_USER, REG_SAM_FLAGS(0)),
];

/// An open registry key, closed when dropped.
pub(crate) struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `Key::open` and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    pub(crate) fn open(parent: HKEY, path: &str, view: REG_SAM_FLAGS) -> Option<Key> {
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
    pub(crate) fn text(&self, name: &str) -> Option<String> {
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

    /// The number of a value.
    pub(crate) fn number(&self, name: &str) -> Option<u32> {
        let mut number = 0u32;
        let mut size = 4u32;
        // SAFETY: `number` holds `size` bytes, and only a value of that kind is read.
        unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                &HSTRING::from(name),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut number).cast()),
                Some(&mut size),
            )
        }
        .is_ok()
        .then_some(number)
    }

    /// The names of the values with their bytes, for values of up to 1024 bytes that hold bytes.
    pub(crate) fn bytes(&self) -> Vec<(String, Vec<u8>)> {
        self.value_names()
            .into_iter()
            .filter_map(|name| {
                let mut bytes = vec![0u8; 1024];
                let mut size = bytes.len() as u32;
                // SAFETY: `bytes` holds `size` bytes.
                let read = unsafe {
                    RegGetValueW(
                        self.0,
                        PCWSTR::null(),
                        &HSTRING::from(&name),
                        RRF_RT_REG_BINARY,
                        None,
                        Some(bytes.as_mut_ptr().cast()),
                        Some(&mut size),
                    )
                };
                read.is_ok().then(|| {
                    bytes.truncate(size as usize);
                    (name, bytes)
                })
            })
            .collect()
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

    pub(crate) fn keys(&self) -> Vec<Key> {
        self.names(|key, index, name, len| {
            // SAFETY: `name` has room for `len` units.
            unsafe { RegEnumKeyExW(key, index, Some(name), len, None, None, None, None) }.is_ok()
        })
        .iter()
        .filter_map(|name| Key::open(self.0, name, REG_SAM_FLAGS(0)))
        .collect()
    }

    fn value_names(&self) -> Vec<String> {
        self.names(|key, index, name, len| {
            let kind: Option<*mut u32> = None;
            // SAFETY: `name` has room for `len` units.
            unsafe { RegEnumValueW(key, index, Some(name), len, None, kind, None, None) }.is_ok()
        })
    }

    /// The names of the values with their texts.
    pub(crate) fn values(&self) -> Vec<(String, String)> {
        self.value_names()
            .into_iter()
            .filter_map(|name| self.text(&name).map(|text| (name, text)))
            .collect()
    }
}

/// The keys straight under `path`, in all of [`HIVES`].
pub(crate) fn subkeys(path: &str) -> Vec<Key> {
    HIVES
        .iter()
        .filter_map(|&(hive, view)| Key::open(hive, path, view))
        .flat_map(|key| key.keys())
        .collect()
}
