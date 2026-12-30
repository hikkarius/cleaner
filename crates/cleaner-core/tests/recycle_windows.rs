#![cfg(windows)]
//! The real Recycle Bin of Windows. Only where `CLEANER_REQUIRE_ELEVATED` is set (CI's Windows
//! runner), so a developer's own Recycle Bin never gets the test's files.
//!
//! Every file here is made by the test in its own temp folder.

use cleaner_core::clean::{Candidate, Checks, Group, Why, recycle, to_recycle_bin};
use cleaner_core::drives::is_fixed;
use cleaner_core::history::{Gone, Record};
use cleaner_core::put_back::{Bin, put_back};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The tests share the Recycle Bin, so they take turns: one test counts its items.
static BIN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn take_turn() -> std::sync::MutexGuard<'static, ()> {
    BIN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn on_ci() -> bool {
    let on = std::env::var_os("CLEANER_REQUIRE_ELEVATED").is_some();
    if !on {
        eprintln!("skipped: runs only on CI, so a developer's Recycle Bin stays as it is");
    }
    on
}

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

/// The full path without the `\\?\` that `canonicalize` puts in front, and without short names.
fn plain(path: &Path) -> PathBuf {
    let full = fs::canonicalize(path).expect("canonical path");
    let text = full.to_str().expect("text");
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text))
}

fn root_of(path: &Path) -> String {
    format!("{}\\", &path.to_str().expect("text")[..2])
}

#[test]
fn a_file_goes_to_the_recycle_bin_and_not_away_for_good() {
    if !on_ci() {
        return;
    }
    let _turn = take_turn();
    let dir = tempfile::tempdir().expect("temp dir");
    let file = plain(dir.path()).join("cleaner-test.log");
    fs::write(&file, vec![7u8; 4096]).expect("write");
    let root = root_of(&file);

    let before = items_in_bin(&root);
    assert_eq!(
        to_recycle_bin(&file),
        Ok(()),
        "Windows says it is in the Recycle Bin"
    );
    assert!(!file.exists(), "the file left its folder");
    assert_eq!(
        items_in_bin(&root),
        before + 1,
        "and is now in the Recycle Bin"
    );

    // And from there back to where it was, as if it had never gone.
    let gone = Gone {
        path: file.to_str().expect("text").to_owned(),
        bytes: 4096,
    };
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let record = Record::new(at, vec![gone]).expect("record");
    let records = std::slice::from_ref(&record);
    assert_eq!(Bin::of(records).count(&record), 1, "it is found there");
    let done = put_back(&record, &Bin::of(records));
    assert_eq!((done.count, done.bytes), (1, 4096), "{done:?}");
    assert_eq!(fs::read(&file).expect("read"), vec![7u8; 4096]);
    assert_eq!(items_in_bin(&root), before, "the Recycle Bin agrees");
}

#[test]
fn a_file_in_use_stays() {
    use std::os::windows::fs::OpenOptionsExt;
    if !on_ci() {
        return;
    }
    let _turn = take_turn();
    let dir = tempfile::tempdir().expect("temp dir");
    let file = plain(dir.path()).join("locked.log");
    fs::write(&file, b"in use").expect("write");
    // Opened with no sharing, as a program that works with it would.
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&file)
        .expect("open");
    assert_eq!(to_recycle_bin(&file), Err(Why::Busy));
    assert!(file.exists());
}

/// A free drive letter, from Z down.
fn free_letter() -> char {
    ('M'..='Z')
        .rev()
        .find(|letter| !Path::new(&format!("{letter}:\\")).exists())
        .expect("a free drive letter")
}

#[test]
fn a_subst_drive_has_no_recycle_bin_so_nothing_there_goes() {
    if !on_ci() {
        return;
    }
    let _turn = take_turn();
    let dir = tempfile::tempdir().expect("temp dir");
    let real = plain(dir.path());
    fs::write(real.join("keep.log"), b"keep").expect("write");
    let letter = free_letter();
    let drive = format!("{letter}:");
    let made = Command::new("subst")
        .arg(&drive)
        .arg(&real)
        .status()
        .expect("runs subst");
    assert!(made.success());

    let on_subst = PathBuf::from(format!("{drive}\\keep.log"));
    let fixed = is_fixed(&format!("{drive}\\"));
    // Windows would delete it for good here: the watch must stop that.
    let recycled = to_recycle_bin(&on_subst);
    let _ = Command::new("subst").arg(&drive).arg("/D").status();

    assert!(!fixed, "a subst letter is not taken for a fixed disk");
    assert_eq!(
        recycled,
        Err(Why::NoRoom),
        "Windows could not put it in a Recycle Bin"
    );
    assert!(real.join("keep.log").exists(), "so the file is still there");
}

#[test]
fn a_folder_with_a_junction_inside_is_left_and_the_target_too() {
    if !on_ci() {
        return;
    }
    let _turn = take_turn();
    // The runner's temp folder is in its own profile: `C:\Users\<name>\AppData\Local\Temp`.
    let temp = plain(&std::env::temp_dir());
    let profile = plain(Path::new(&std::env::var("USERPROFILE").expect("profile")));
    let own = profile.to_str().expect("text").to_owned();
    assert!(temp.starts_with(&profile), "{temp:?} is in {profile:?}");

    let target = tempfile::tempdir().expect("temp dir");
    let precious = plain(target.path()).join("precious.txt");
    fs::write(&precious, b"keep").expect("write");

    let stamp = std::process::id();
    let holder = temp.join(format!("cleaner-holder-{stamp}"));
    let plain_folder = temp.join(format!("cleaner-plain-{stamp}"));
    fs::create_dir_all(&holder).expect("mkdir");
    fs::create_dir_all(&plain_folder).expect("mkdir");
    fs::write(holder.join("a.tmp"), b"x").expect("write");
    fs::write(plain_folder.join("a.tmp"), b"x").expect("write");
    let junction = holder.join("link");
    let linked = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction)
        .arg(target.path())
        .status()
        .expect("runs mklink");
    assert!(linked.success());

    let candidate = |id, path: &Path| Candidate {
        id,
        group: Group::Temp,
        path: path.to_str().expect("text").to_owned(),
        is_folder: true,
        bytes: 2,
        newest: None,
    };
    let both = [candidate(0, &holder), candidate(1, &plain_folder)];
    let chosen: Vec<&Candidate> = both.iter().collect();
    let checks = Checks {
        on_fixed_drive: &is_fixed,
        profile: Some(&own),
    };
    // A month from now, so the files made just now are old enough.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
        + 30 * 24 * 60 * 60;
    let outcome = recycle(&chosen, now, &checks, to_recycle_bin, |_| true);

    let holder_left = holder.exists();
    let _ = fs::remove_dir(&junction);
    let _ = fs::remove_dir_all(&holder);

    assert_eq!(outcome.recycled, 1, "{outcome:?}");
    assert_eq!(outcome.left.len(), 1, "{outcome:?}");
    assert_eq!(outcome.left[0].why, Why::Link);
    assert!(
        !plain_folder.exists(),
        "the plain folder went to the Recycle Bin"
    );
    assert!(holder_left, "the folder with a junction stayed");
    assert!(
        precious.exists(),
        "and what the junction points to is untouched"
    );
}
