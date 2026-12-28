import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ScanProgress = { files: number; folders: number; bytes: number; skipped: number };

type ScanItem = { name: string; bytes: number; is_folder: boolean };

export type ScanSummary = {
  root: string;
  bytes: number;
  file_count: number;
  folder_count: number;
  skipped: number;
  elapsed_ms: number;
  largest: ScanItem[];
};

/** What the Rust core reports when a scan does not finish. */
export type ScanFailure = "busy" | "not_a_folder" | "cancelled" | "failed";

export type ScanOutcome = { ok: true; summary: ScanSummary } | { ok: false; failure: ScanFailure };

const FAILURES: ScanFailure[] = ["busy", "not_a_folder", "cancelled", "failed"];

const MESSAGES: Record<ScanFailure, string> = {
  busy: "Уже йде інше сканування. Дочекайся його або зупини.",
  not_a_folder: "Цей диск чи папку не вдалося відкрити.",
  cancelled: "Сканування зупинено.",
  failed: "Сканування не вдалося. Спробуй ще раз.",
};

/** Scans a drive root such as "C:\" or a folder, and says how it ended. */
export async function startScan(root: string): Promise<ScanOutcome> {
  try {
    return { ok: true, summary: await invoke<ScanSummary>("start_scan", { root }) };
  } catch (error) {
    const failure = FAILURES.find((f) => f === error) ?? "failed";
    return { ok: false, failure };
  }
}

export async function cancelScan(): Promise<void> {
  await invoke("cancel_scan");
}

/** Calls `onProgress` with the counters while a scan runs. Returns the function that stops listening. */
export function onScanProgress(onProgress: (progress: ScanProgress) => void): Promise<UnlistenFn> {
  return listen<ScanProgress>("scan-progress", (event) => onProgress(event.payload));
}

export function failureMessage(failure: ScanFailure): string {
  return MESSAGES[failure];
}

/** "1,4 с" or "2 хв 05 с". */
export function formatDuration(ms: number): string {
  const seconds = Math.max(0, ms) / 1000;
  if (seconds < 60) {
    const text = new Intl.NumberFormat("uk-UA", { maximumFractionDigits: 1 }).format(seconds);
    return `${text} с`;
  }
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)} хв ${String(whole % 60).padStart(2, "0")} с`;
}
