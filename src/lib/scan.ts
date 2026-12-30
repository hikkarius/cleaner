import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Category, CategoryTotal } from "./categories";
import type { Class } from "./classes";
import { formatBytes } from "./format";
import type { Opened } from "./opened";
import type { Refusal } from "./pick";

export type ScanProgress = { files: number; folders: number; bytes: number; skipped: number };

export type ScanSummary = {
  root: string;
  bytes: number;
  /** Files kept only in the cloud: they take no space here. */
  in_cloud: number;
  file_count: number;
  folder_count: number;
  skipped: number;
  elapsed_ms: number;
  /** "fast": read from the drive's table of files; "walk": folder by folder. */
  method: "fast" | "walk";
  /** What each group takes, biggest first. */
  categories: CategoryTotal[];
};

export type Entry = {
  name: string;
  bytes: number;
  /** What is only in the cloud, on top of `bytes`. */
  in_cloud: number;
  is_folder: boolean;
  file_count: number;
  modified: number | null;
  unreadable: boolean;
  class: Class;
  opened: Opened | null;
  /** Why it can't be sent to the Recycle Bin by hand; null when it can. */
  refusal: Refusal | null;
};

export type Listing = { bytes: number; entries: Entry[]; hidden_count: number; hidden_bytes: number };

export type FileHit = {
  folders: string[];
  name: string;
  bytes: number;
  modified: number | null;
  class: Class;
  opened: Opened | null;
  /** Why it can't be sent to the Recycle Bin by hand; null when it can. */
  refusal: Refusal | null;
  /** In a personal folder, so it is never marked together with others. */
  personal: boolean;
};

/** The biggest files, and the big ones left out because they are not the person's to clean. */
export type Biggest = { files: FileHit[]; untouchable_count: number; untouchable_bytes: number };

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

/** One folder of the last scan; `path` is folder names from the scanned root down. Null if it is gone. */
export async function loadEntries(path: string[]): Promise<Listing | null> {
  try {
    return await invoke<Listing>("folder_entries", { path });
  } catch {
    return null;
  }
}

/**
 * The biggest files anywhere in the last scan, or of one group, or with these words in the name; empty if there
 * is none. Without `all` and words, only those worth a look: at least 1 GB and the person's to clean.
 */
export async function loadBiggestFiles(only: Category | null, named: string, all: boolean): Promise<Biggest> {
  try {
    return await invoke<Biggest>("biggest_files", { only, named, all });
  } catch {
    return { files: [], untouchable_count: 0, untouchable_bytes: 0 };
  }
}

/** Says how much of a file or folder is only in OneDrive or the like; empty when nothing is. */
export function cloudNote(entry: { bytes: number; in_cloud: number }): string {
  if (entry.in_cloud <= 0) return "";
  const size = formatBytes(entry.in_cloud);
  return entry.bytes > 0 ? `ще ${size} лише в хмарі` : `лише в хмарі: ${size}`;
}

/** "C:\Users\Artur" from the drive root and folder names. */
export function joinPath(root: string, folders: string[]): string {
  const base = root.endsWith("\\") ? root : `${root}\\`;
  return base + folders.join("\\");
}

/** "12 бер. 2025 р." from seconds since 1970; empty when unknown. */
export function formatDate(seconds: number | null): string {
  if (seconds === null) return "";
  return new Intl.DateTimeFormat("uk-UA", { day: "numeric", month: "short", year: "numeric" }).format(
    new Date(seconds * 1000),
  );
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
