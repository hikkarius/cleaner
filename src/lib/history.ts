import { invoke } from "@tauri-apps/api/core";
import { count, formatBytes } from "./format";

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

/** What came of putting a clean-up back, as the Rust core's `put_back::PutBack`. */
export type PutBack = {
  count: number;
  bytes: number;
  /** No more in the Recycle Bin. */
  missing: number;
  /** Something is at their place already. */
  taken: number;
  failed: number;
  /** Their names were not kept. */
  unnamed: number;
};

/** Puts the things of the clean-up written down at `at` back from the Recycle Bin; null if it could not run. */
export async function putBack(at: number): Promise<PutBack | null> {
  try {
    return await invoke<PutBack>("put_back", { at });
  } catch {
    return null;
  }
}

/** How many things of each past clean-up, by its time, are still in the Recycle Bin. */
export async function loadInBin(): Promise<Map<number, number>> {
  try {
    return new Map(await invoke<[number, number][]>("still_in_bin"));
  } catch {
    return new Map();
  }
}

/** What to tell the person once things are back, in words. */
export function backLine(done: PutBack | null): string {
  if (!done) return "Не вдалося повернути. Спробуй через Кошик.";
  const n = (number: number) => number.toLocaleString("uk-UA");
  return [
    done.count > 0 ? `Повернуто: ${things(done.count)}, ${formatBytes(done.bytes)}. У списках з'явиться після нового сканування.` : "",
    done.missing > 0 ? `У Кошику вже немає: ${n(done.missing)}.` : "",
    done.taken > 0 ? `На старому місці вже є щось із такою назвою: ${n(done.taken)}. Лишилось у Кошику.` : "",
    done.failed > 0 ? `Windows не дала повернути: ${n(done.failed)}.` : "",
    done.unnamed > 0 ? `Назви ще ${n(done.unnamed)} не збереглися, їх шукай у Кошику.` : "",
  ]
    .filter(Boolean)
    .join(" ");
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
