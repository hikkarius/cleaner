#![cfg(windows)]
//! Sending a file to the real Recycle Bin of Windows. Only where `CLEANER_REQUIRE_ELEVATED` is set
//! (CI's Windows runner), so a developer's own Recycle Bin never gets the test's file.

use cleaner_core::clean::to_recycle_bin;
use std::fs;

/// How many items the Recycle Bin of the drive at `root` holds.
#[allow(unsafe_code)]
fn items_in_bin(root: &str) -> i64 {
    use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    use windows::core::HSTRING;

    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is ours, sized as the call asks.
    unsafe { SHQueryRecycleBinW(&HSTRING::from(root), &mut info) }.expect("asks the Recycle Bin");
    info.i64NumItems
}

#[test]
fn a_file_goes_to_the_recycle_bin_and_not_away_for_good() {
    if std::env::var_os("CLEANER_REQUIRE_ELEVATED").is_none() {
        eprintln!("skipped: runs only on CI, so a developer's Recycle Bin stays as it is");
        return;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("cleaner-test.log");
    fs::write(&file, vec![7u8; 4096]).expect("write");
    let full = fs::canonicalize(&file).expect("canonical path");
    let root = format!("{}\\", &full.to_str().expect("text")[4..6]);

    let before = items_in_bin(&root);
    to_recycle_bin(std::slice::from_ref(&file));
    assert!(!file.exists(), "the file left its folder");
    assert_eq!(
        items_in_bin(&root),
        before + 1,
        "and is now in the Recycle Bin"
    );
}
