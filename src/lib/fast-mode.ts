import { invoke } from "@tauri-apps/api/core";

/** Whether the program runs with administrator rights; null outside the Tauri window. */
export async function loadFastMode(): Promise<boolean | null> {
  try {
    return await invoke<boolean>("fast_mode");
  } catch {
    return null;
  }
}

/** What went wrong when asking for administrator rights. */
type RestartFailure = "declined" | "failed";

const MESSAGES: Record<RestartFailure, string> = {
  declined: "Windows не дала прав адміністратора. Сканування працює у звичайному режимі.",
  failed: "Не вдалося перезапустити програму. Спробуй ще раз.",
};

/**
 * Starts the program again with administrator rights; Windows asks first. On success this window
 * closes and the new one opens, so there is nothing to return. Otherwise returns what to tell the person.
 */
export async function restartAsAdmin(): Promise<string | null> {
  try {
    await invoke("restart_as_admin");
    return null;
  } catch (error) {
    return error === "declined" ? MESSAGES.declined : MESSAGES.failed;
  }
}
