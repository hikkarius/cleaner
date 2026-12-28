//! The window: it only passes requests to `cleaner_core` and sends answers back.

use cleaner_core::AppInfo;
use cleaner_core::classify::{below_drive, drive_of};
use cleaner_core::drives::Drive;
use cleaner_core::elevation::{RelaunchError, is_elevated, relaunch_elevated};
use cleaner_core::fast_scan::scan_best;
use cleaner_core::opened::History;
use cleaner_core::scan::{
    FileHit, FolderNode, Listing, Place, ScanError, ScanProgress, ScanSummary, find_folder,
    largest_files, list_entries,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// How many entries of one folder the folder view gets at most.
const ENTRIES_LIMIT: usize = 300;
/// How many of the biggest files the list shows.
const LARGEST_FILES_LIMIT: usize = 100;
/// How often the window gets the scan's counters.
const PROGRESS_EVERY: Duration = Duration::from_millis(150);

/// The scan that is running now, if any (only one at a time), and the tree of the last finished one.
#[derive(Default)]
struct Scans {
    current: Mutex<Option<Arc<ScanProgress>>>,
    last: Mutex<Option<Arc<LastScan>>>,
}

/// A finished scan: its tree, where it lies, and this computer's hints on when things were opened.
struct LastScan {
    tree: FolderNode,
    drive: String,
    base: Vec<String>,
    history: History,
}

impl LastScan {
    /// Where the folder at `below` (names below the drive) lies.
    fn place<'a>(&'a self, below: &'a [String]) -> Place<'a> {
        Place {
            drive: &self.drive,
            below,
            history: &self.history,
        }
    }
}

/// Marks the scan as running until dropped, so every way out of `start_scan` frees the slot.
struct RunningScan<'a>(&'a Scans);

impl Drop for RunningScan<'_> {
    fn drop(&mut self) {
        if let Ok(mut current) = self.0.current.lock() {
            *current = None;
        }
    }
}

/// Stops the progress thread when dropped.
struct StopFlag(Arc<AtomicBool>);

impl Drop for StopFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn app_info() -> AppInfo {
    cleaner_core::app_info()
}

/// Asking Windows about a disconnected network drive can take seconds, so this runs off the window's thread.
#[tauri::command]
async fn list_drives() -> Vec<Drive> {
    tauri::async_runtime::spawn_blocking(cleaner_core::drives::list_drives)
        .await
        .unwrap_or_default()
}

/// Scans `root` (a drive such as `C:\` or a folder) and sends `scan-progress` events while it runs.
/// With administrator rights a whole NTFS drive is read through its table of files, which is faster.
/// Errors are short codes the window turns into words: `busy`, `not_a_folder`, `cancelled`, `failed`.
#[tauri::command]
async fn start_scan(
    app: AppHandle,
    scans: State<'_, Scans>,
    root: String,
) -> Result<ScanSummary, String> {
    let progress = Arc::new(ScanProgress::default());
    {
        let mut current = scans.current.lock().map_err(|_| "failed".to_owned())?;
        if current.is_some() {
            return Err("busy".into());
        }
        *current = Some(Arc::clone(&progress));
    }
    let _running = RunningScan(&scans);
    // Free the previous tree before building a new one: on a full drive it can take hundreds of MB.
    if let Ok(mut last) = scans.last.lock() {
        *last = None;
    }

    let done = Arc::new(AtomicBool::new(false));
    let _stop_ticker = StopFlag(Arc::clone(&done));
    {
        let (app, progress, done) = (app.clone(), Arc::clone(&progress), Arc::clone(&done));
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                // The window may be closing; a lost progress event does no harm.
                let _ = app.emit("scan-progress", progress.snapshot());
                std::thread::sleep(PROGRESS_EVERY);
            }
        });
    }

    let started = Instant::now();
    let result = {
        let (root, progress) = (root.clone(), Arc::clone(&progress));
        // The hints on opening are read with the scan, so the folder view needs no second wait.
        tauri::async_runtime::spawn_blocking(move || {
            scan_best(Path::new(&root), &progress).map(|found| (found, History::gather()))
        })
        .await
    };
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match result {
        Ok(Ok(((tree, method), history))) => {
            let (drive, base) = (drive_of(&root), below_drive(&root));
            let summary = ScanSummary::new(root, &tree, &progress, elapsed_ms, method);
            if let Ok(mut last) = scans.last.lock() {
                *last = Some(Arc::new(LastScan {
                    tree,
                    drive,
                    base,
                    history,
                }));
            }
            Ok(summary)
        }
        Ok(Err(ScanError::NotAFolder)) => Err("not_a_folder".into()),
        Ok(Err(ScanError::Cancelled)) => Err("cancelled".into()),
        Err(_) => Err("failed".into()),
    }
}

/// Whether the program runs with administrator rights, so a whole NTFS drive is scanned the fast way.
#[tauri::command]
fn fast_mode() -> bool {
    is_elevated()
}

/// Starts the program again with administrator rights and closes this copy. Windows asks the person
/// first, and waiting for the answer must not freeze the window. Errors: `declined`, `failed`.
#[tauri::command]
async fn restart_as_admin(app: AppHandle) -> Result<(), String> {
    let asked = tauri::async_runtime::spawn_blocking(relaunch_elevated)
        .await
        .map_err(|_| "failed".to_owned())?;
    match asked {
        Ok(()) => {
            app.exit(0);
            Ok(())
        }
        Err(RelaunchError::Declined) => Err("declined".into()),
        Err(RelaunchError::Failed) => Err("failed".into()),
    }
}

/// Stops the running scan, if there is one.
#[tauri::command]
fn cancel_scan(scans: State<'_, Scans>) {
    if let Ok(current) = scans.current.lock()
        && let Some(progress) = current.as_ref()
    {
        progress.cancel();
    }
}

/// The last scan's tree, shared so the lock is held only for a moment.
fn last_scan(scans: &Scans) -> Result<Arc<LastScan>, String> {
    let last = scans.last.lock().map_err(|_| "failed".to_owned())?;
    last.clone().ok_or_else(|| "no_scan".to_owned())
}

/// The contents of one folder of the last scan; `path` is folder names from the scanned root down.
/// Errors: `no_scan` (nothing scanned yet), `not_found` (no such folder), `failed`.
#[tauri::command]
async fn folder_entries(scans: State<'_, Scans>, path: Vec<String>) -> Result<Listing, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let folder = find_folder(&last.tree, &path).ok_or("not_found")?;
        let at: Vec<String> = last.base.iter().chain(&path).cloned().collect();
        Ok(list_entries(folder, &last.place(&at), ENTRIES_LIMIT))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// The biggest files anywhere in the last scan; a full drive takes a moment, so it runs off the window's thread.
/// Errors: `no_scan`, `failed`.
#[tauri::command]
async fn biggest_files(scans: State<'_, Scans>) -> Result<Vec<FileHit>, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        largest_files(&last.tree, &last.place(&last.base), LARGEST_FILES_LIMIT)
    })
    .await
    .map_err(|_| "failed".to_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Scans::default())
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_drives,
            start_scan,
            cancel_scan,
            fast_mode,
            restart_as_admin,
            folder_entries,
            biggest_files
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
