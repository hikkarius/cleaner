import { invoke } from "@tauri-apps/api/core";
import { CATEGORIES } from "./categories";
import type { ScanProgress, ScanSummary } from "./scan";

/** What an earlier scan of a drive found, shown until the new one ends. */
export type LastScan = { /** When it ended, seconds since 1970. */ at: number; summary: ScanSummary };

const key = (root: string) => `scan ${root.toUpperCase()}`;

/** Remembers the totals on this computer; no names of files or folders are among them. */
export function saveScan(summary: ScanSummary, at: number): void {
  try {
    localStorage.setItem(key(summary.root), JSON.stringify({ at, summary }));
  } catch {
    // Not remembered: the next start waits for its scan.
  }
}

/** The last scan of `root`; null when there is none, or when another version wrote it in its own way. */
export function savedScan(root: string): LastScan | null {
  try {
    const saved = JSON.parse(localStorage.getItem(key(root)) ?? "null") as LastScan | null;
    const known = saved && saved.at > 0 && saved.summary.categories.every((c) => c.category in CATEGORIES && c.bytes >= 0);
    return known ? saved : null;
  } catch {
    return null;
  }
}

/** Takes up the last scan of the drive, folders and all, if it is recent; null when it must be scanned anew. */
export async function openKeptScan(root: string): Promise<LastScan | null> {
  try {
    return await invoke<LastScan | null>("open_kept_scan", { root });
  } catch {
    return null;
  }
}

/** Below this share nothing can be told yet. */
const TOO_EARLY = 0.05;

/**
 * How far the scan has got, 0 to 1, and how many seconds are left, by the scan before it. Null when there
 * is nothing to compare with: no earlier scan, or that one read the drive another way.
 */
export function outlook(
  last: LastScan | null,
  progress: ScanProgress | null,
  fast: boolean,
  elapsedMs: number,
): { share: number; seconds: number | null } | null {
  if (!last || last.summary.file_count <= 0 || last.summary.elapsed_ms <= 0) return null;
  if ((last.summary.method === "fast") !== fast) return null;
  // The fast way counts files only at its end, so there the time tells.
  const share = Math.min(0.99, fast ? elapsedMs / last.summary.elapsed_ms : (progress?.files ?? 0) / last.summary.file_count);
  if (share < TOO_EARLY) return { share, seconds: null };
  return { share, seconds: (elapsedMs * (1 - share)) / share / 1000 };
}

/** "Ще приблизно 20 секунд". */
export function leftLine(seconds: number | null): string {
  if (seconds === null) return "";
  if (seconds < 8) return "Ще кілька секунд";
  if (seconds < 55) return `Ще приблизно ${Math.ceil(seconds / 10) * 10} секунд`;
  return `Ще приблизно ${Math.max(1, Math.round(seconds / 60))} хв`;
}
