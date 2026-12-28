//! The window: it only passes requests to `cleaner_core` and sends answers back.

use cleaner_core::AppInfo;
use cleaner_core::drives::Drive;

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info, list_drives])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
