import { invoke } from "@tauri-apps/api/core";
import { count } from "./format";

type PastCleanup = {
  /** Seconds since 1970. */
  at: number;
  count: number;
  bytes: number;
  /** The biggest things of it, biggest first. */
  biggest: { path: string; bytes: number }[];
};

/** Everything the program has sent to the Recycle Bin, as the Rust core's `history::Past`. */
export type Past = { bytes: number; times: number; records: PastCleanup[] };

/** Past clean-ups, newest first; null if they could not be read. */
export async function loadPast(): Promise<Past | null> {
  try {
    return await invoke<Past>("past_cleanups");
  } catch {
    return null;
  }
}

/** "сьогодні, 14:05", "вчора, 9:30" or "12 бер. 2026 р., 14:05". */
export function formatWhen(seconds: number, now: Date): string {
  const at = new Date(seconds * 1000);
  const time = new Intl.DateTimeFormat("uk-UA", { hour: "numeric", minute: "2-digit" }).format(at);
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  if (at.toDateString() === now.toDateString()) return `сьогодні, ${time}`;
  if (at.toDateString() === yesterday.toDateString()) return `вчора, ${time}`;
  const day = new Intl.DateTimeFormat("uk-UA", { day: "numeric", month: "short", year: "numeric" }).format(at);
  return `${day}, ${time}`;
}

/** "1 раз", "3 рази", "12 разів". */
export const times = (n: number) => count(n, "раз", "рази", "разів");

/** "1 річ", "3 речі", "12 речей". */
export const things = (n: number) => count(n, "річ", "речі", "речей");
