import { invoke } from "@tauri-apps/api/core";

const KEY = "update-tried";

/** The number of a newer published version; null if there is none or it could not be looked up. */
export async function findUpdate(): Promise<string | null> {
  try {
    return await invoke<string | null>("find_update");
  } catch {
    return null;
  }
}

/** Installs the version found; on success the program closes, so a return means it failed. */
export async function installUpdate(): Promise<void> {
  try {
    await invoke("install_update");
  } catch {
    // The caller offers the version in the menu instead.
  }
}

/** Whether the program already tried to install this version by itself. */
export function triedBefore(version: string): boolean {
  try {
    return localStorage.getItem(KEY) === version;
  } catch {
    // With nothing remembered it could go round for ever, so then the person decides.
    return true;
  }
}

export function rememberTry(version: string): void {
  try {
    localStorage.setItem(KEY, version);
  } catch {
    // `triedBefore` then says yes, so nothing is tried by itself.
  }
}
