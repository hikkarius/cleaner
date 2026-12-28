#![cfg(windows)]
//! The fast scan on a real NTFS drive. It needs administrator rights, so without them it is skipped,
//! unless `CLEANER_REQUIRE_ELEVATED` is set: CI's Windows runner sets it, so there the test cannot
//! pass by skipping.

use cleaner_core::elevation::is_elevated;
use cleaner_core::fast_scan::scan_best;
use cleaner_core::scan::{ScanMethod, ScanProgress, find_folder, scan};
use std::fs;
use std::path::Path;
use std::time::Instant;

/// Asks Windows to write everything it holds for drive `letter`, so the table on the disk has the
/// files this test has just made.
#[allow(unsafe_code)]
fn flush_drive(letter: char) {
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers,
        OPEN_EXISTING,
    };
    use windows::core::HSTRING;

    let path = HSTRING::from(format!(r"\\.\{letter}:"));
    // SAFETY: the handle is used only for the flush and closed once.
    unsafe {
        let handle = CreateFileW(
            &path,
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .expect("opens the drive to flush it");
        let flushed = FlushFileBuffers(handle);
        let _ = CloseHandle(handle);
        flushed.expect("flushes the drive");
    }
}

#[test]
fn reads_the_drive_table_and_counts_hard_links_once() {
    if !is_elevated() {
        assert!(
            std::env::var_os("CLEANER_REQUIRE_ELEVATED").is_none(),
            "CLEANER_REQUIRE_ELEVATED is set, but this process has no administrator rights"
        );
        eprintln!("skipped: the fast scan needs administrator rights");
        return;
    }

    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("a.bin"), vec![1u8; 1000]).expect("write a");
    fs::create_dir(dir.path().join("sub")).expect("sub");
    fs::write(dir.path().join("sub").join("b.bin"), vec![2u8; 5000]).expect("write b");
    fs::hard_link(
        dir.path().join("a.bin"),
        dir.path().join("sub").join("link.bin"),
    )
    .expect("link");

    // `\\?\C:\Users\...\Temp\.tmpXYZ`, with the real long names the table holds.
    let full = fs::canonicalize(dir.path()).expect("canonical path");
    let full = full.to_str().expect("path is text");
    let rest = full.strip_prefix(r"\\?\").expect("a local drive path");
    let letter = rest.chars().next().expect("drive letter");
    let folders: Vec<String> = rest[3..].split('\\').map(str::to_owned).collect();
    flush_drive(letter);

    let progress = ScanProgress::default();
    let started = Instant::now();
    let (tree, method) = scan_best(Path::new(&format!("{letter}:\\")), &progress).expect("scans");
    eprintln!(
        "fast scan of {letter}: {} files, {} folders, {} bytes in {:?}",
        tree.file_count,
        tree.folder_count,
        tree.bytes,
        started.elapsed()
    );
    assert_eq!(method, ScanMethod::Fast);
    assert!(tree.file_count > 10_000, "a system drive holds many files");

    let folder = find_folder(&tree, &folders).expect("the test folder is in the table");
    // a.bin and its hard link are one file of 1000 bytes; b.bin adds 5000.
    assert_eq!(
        (folder.bytes, folder.file_count, folder.folder_count),
        (6000, 2, 1)
    );

    // The folder walk sees the hard link as a second file: the difference the fast scan removes.
    let walked = scan(dir.path(), &ScanProgress::default()).expect("walks");
    assert_eq!((walked.bytes, walked.file_count), (7000, 3));
}
