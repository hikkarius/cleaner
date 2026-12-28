//! The window: it only passes requests to `cleaner_core` and sends answers back.

use cleaner_core::AppInfo;

#[tauri::command]
fn app_info() -> AppInfo {
    cleaner_core::app_info()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
