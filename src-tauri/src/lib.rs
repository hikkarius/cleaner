//! The window: it only passes requests to `cleaner_core` and sends answers back.

use cleaner_core::AppInfo;
use cleaner_core::drives::Drive;
use cleaner_core::scan::{ScanError, ScanProgress, ScanSummary, scan};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// How many of the biggest entries the summary lists.
const LARGEST_LIMIT: usize = 12;
/// How often the window gets the scan's counters.
const PROGRESS_EVERY: Duration = Duration::from_millis(150);

/// The scan that is running now, if any: only one at a time.
#[derive(Default)]
struct Scans {
    current: Mutex<Option<Arc<ScanProgress>>>,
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
        tauri::async_runtime::spawn_blocking(move || scan(Path::new(&root), &progress)).await
    };
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match result {
        Ok(Ok(tree)) => Ok(ScanSummary::new(
            root,
            &tree,
            &progress,
            elapsed_ms,
            LARGEST_LIMIT,
        )),
        Ok(Err(ScanError::NotAFolder)) => Err("not_a_folder".into()),
        Ok(Err(ScanError::Cancelled)) => Err("cancelled".into()),
        Err(_) => Err("failed".into()),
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Scans::default())
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_drives,
            start_scan,
            cancel_scan
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
