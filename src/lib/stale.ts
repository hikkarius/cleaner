import { invoke } from "@tauri-apps/api/core";
import { openedLine, type Opened } from "./opened";
import type { Theme } from "./personal";
import type { Refusal } from "./pick";
import { formatDate } from "./scan";

const DAY = 24 * 60 * 60;

/** One thing not touched for long, as the Rust core's `stale::Old`. */
export type Old = {
  folders: string[];
  name: string;
  is_folder: boolean;
  bytes: number;
  in_cloud: number;
  file_count: number;
  modified: number | null;
  opened: Opened | null;
  what: string;
  personal: Theme | null;
  refusal: Refusal | null;
};

export type OldThings = {
  things: Old[];
  hidden_count: number;
  /** Since when Windows here notes the opening of files (seconds since 1970); null when it does not. */
  known_since: number | null;
};

/** How long nobody touched it, in days. */
export const AGES = [
  { days: 182, label: "Пів року" },
  { days: 365, label: "Рік" },
  { days: 730, label: "2 роки" },
];

/** What was not touched for `days`; null if it could not be found out. */
export async function loadOld(days: number): Promise<OldThings | null> {
  try {
    return await invoke<OldThings>("old_things", { days });
  } catch {
    return null;
  }
}

/** When it was last touched. An opening later than `days` ago is from the first days of this Windows, when files were only copied in. */
export function touchedLine(old: Old, days: number, now: number): string {
  const changed = old.modified === null ? "" : `змінено ${formatDate(old.modified)}`;
  if (old.opened && old.opened.at < now - days * DAY) return [openedLine(old.opened, null, now), changed].filter(Boolean).join(", ");
  return old.opened ? `${changed}, у цьому Windows не відкривали` : changed;
}

/** What the dates rest on, in words. */
export function basisLine(since: number | null, days: number, now: number): string {
  if (since === null) return "Windows тут не записує, коли відкривали файли, тож дивлюся, коли їх востаннє змінювали.";
  if (since > now - days * DAY)
    return `Windows на цьому комп'ютері пам'ятає відкриття лише з ${formatDate(since)}, тож давніше видно за датою зміни.`;
  return "Дата приблизна: антивірус чи пошук теж можуть відкрити файл.";
}
