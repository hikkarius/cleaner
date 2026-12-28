#![cfg(windows)]
//! The fast scan on a real NTFS drive. It needs administrator rights, so without them it is skipped,
//! unless `CLEANER_REQUIRE_ELEVATED` is set: CI's Windows runner sets it, so there the test cannot
//! pass by skipping.

use cleaner_core::elevation::is_elevated;
use cleaner_core::fast_scan::scan_best;
use cleaner_core::scan::{ScanMethod, ScanProgress, find_folder, scan};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// Asks Windows to write everything it holds for drive `letter`, so the table on the disk has the
/// files this test has just made. The handle can write, as a flush needs, but nothing is written.
fn flush_drive(letter: char) {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\{letter}:"))
        .expect("opens the drive to flush it")
        .sync_all()
        .expect("flushes the drive");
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
    // A junction and a directory symbolic link to `sub`: both point elsewhere and must not show up.
    let junction = dir.path().join("junction");
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction)
        .arg(dir.path().join("sub"))
        .output()
        .expect("runs mklink");
    assert!(made.status.success(), "mklink /J failed: {made:?}");
    std::os::windows::fs::symlink_dir(dir.path().join("sub"), dir.path().join("symlink"))
        .expect("directory symlink");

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
    // a.bin and its hard link are one file of 1000 bytes; b.bin adds 5000. The junction and the
    // symbolic link are not there, so `sub` is the only folder.
    assert_eq!(
        (folder.bytes, folder.file_count, folder.folder_count),
        (6000, 2, 1)
    );
    let names: Vec<&str> = folder.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["sub"]);

    // The folder walk sees the hard link as a second file: the difference the fast scan removes.
    let walked = scan(dir.path(), &ScanProgress::default()).expect("walks");
    assert_eq!((walked.bytes, walked.file_count), (7000, 3));
}
