import { invoke } from "@tauri-apps/api/core";

export type AppInfo = { name: string; version: string };

/** Asks the Rust core for the program's name and version; null outside the Tauri window. */
export async function loadAppInfo(): Promise<AppInfo | null> {
  try {
    return await invoke<AppInfo>("app_info");
  } catch {
    return null;
  }
}
