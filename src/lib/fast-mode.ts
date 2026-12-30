import { invoke } from "@tauri-apps/api/core";

/** Whether the program runs with administrator rights; null outside the Tauri window. */
export async function loadFastMode(): Promise<boolean | null> {
  try {
    return await invoke<boolean>("fast_mode");
  } catch {
    return null;
  }
}

/** The drive the program was started again to scan at once; null when the person opened it. */
export async function askedToScan(): Promise<string | null> {
  try {
    return await invoke<string | null>("asked_to_scan");
  } catch {
    return null;
  }
}

const KEY = "fast-mode";

/** Whether the person turned the fast mode on, so each new scan asks for administrator rights. */
export function wantsFast(): boolean {
  try {
    return localStorage.getItem(KEY) === "on";
  } catch {
    return false;
  }
}

export function keepFast(on: boolean): void {
  try {
    localStorage.setItem(KEY, on ? "on" : "off");
  } catch {
    // Not remembered: the next start is an ordinary one.
  }
}

/** What went wrong when asking for administrator rights. */
type RestartFailure = "declined" | "failed";

const MESSAGES: Record<RestartFailure, string> = {
  declined: "Права адміністратора не надано, тож сканування працює у звичайному режимі.",
  failed: "Не вдалося перезапустити програму. Спробуй ще раз.",
};

/**
 * Starts the program again with administrator rights, to scan `root`; Windows asks first. On success this window
 * closes and the new one opens, so there is nothing to return. Otherwise returns what to tell the person.
 */
export async function restartAsAdmin(root: string): Promise<string | null> {
  try {
    await invoke("restart_as_admin", { root });
    return null;
  } catch (error) {
    return error === "declined" ? MESSAGES.declined : MESSAGES.failed;
  }
}
