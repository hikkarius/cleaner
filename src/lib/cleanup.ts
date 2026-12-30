import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type CleanupItem = {
  id: number;
  group: GroupName;
  path: string;
  is_folder: boolean;
  bytes: number;
  newest: number | null;
};

type GroupName = "temp" | "caches" | "installers";

/** A group of the "can be cleaned" screen, as the Rust core's `clean::GroupView`. */
export type CleanupGroup = {
  group: GroupName;
  title: string;
  what: string;
  on_by_default: boolean;
  bytes: number;
  /** Every item of the group; `items` holds only the biggest of them. */
  ids: number[];
  items: CleanupItem[];
};

/** Why a thing was left where it is, as the Rust core's `clean::Why`. */
export type Why = "changed" | "busy" | "no_room" | "too_many" | "link" | "not_allowed" | "last_copy" | "personal";

type Left = { path: string; group: GroupName | null; bytes: number; why: Why };

/** What came of a clean-up, as the Rust core's `clean::Outcome`. */
export type Outcome = {
  recycled: number;
  recycled_bytes: number;
  /** Its time in the history, by which it can be put back; null when nothing went. */
  at: number | null;
  left: Left[];
  /** Things never tried, because the person stopped the clean-up. */
  not_reached: number;
};

export type CleanupProgress = { done: number; total: number };

export const WHY: Record<Why, string> = {
  busy: "Зараз відкриті або Windows не дає їх чіпати",
  no_room: "Не вміщаються в Кошик: Windows видалила б їх назавжди",
  changed: "Змінилися або зникли після сканування",
  too_many: "У папці забагато файлів, щоб перевірити кожен",
  link: "Містять посилання на іншу папку",
  not_allowed: "Захищені правилами безпеки",
  last_copy: "Інших копій уже немає або вони змінилися, тож ця лишається",
  personal: "Особисті: переглянь і прибирай по одному",
};

/** What was left, gathered by reason, the biggest reason and the biggest things first. */
export function leftByReason(left: Left[]): { reason: string; bytes: number; items: Left[] }[] {
  return (Object.keys(WHY) as Why[])
    .map((why) => {
      const items = left.filter((l) => l.why === why).sort((a, b) => b.bytes - a.bytes);
      return { reason: WHY[why], bytes: items.reduce((sum, i) => sum + i.bytes, 0), items };
    })
    .filter((g) => g.items.length > 0)
    .sort((a, b) => b.bytes - a.bytes);
}

/** Whether a cache stayed because its program is open: closing it would help. */
export function closeProgramsHelps(left: Left[]): boolean {
  return left.some((l) => l.group === "caches" && l.why === "busy");
}

/** The offer of the "can be cleaned" screen, as the Rust core's `clean::CleanupOffer`. */
export type CleanupOffer = { generation: number; groups: CleanupGroup[]; elsewhere: Elsewhere[] };

/** A cache that its own program empties, and how, as the Rust core's `clean::Elsewhere`. */
type Elsewhere = { title: string; how: string; bytes: number };

/**
 * Why there is no offer: the drive was already cleaned since the scan (`rescan`), or the program
 * runs as another account than the one signed in (`other_user`).
 */
export type NoOffer = "rescan" | "other_user";

/** What the last scan found that can be cleaned; why not, if the core says; null if it failed. */
export async function loadCleanup(): Promise<CleanupOffer | NoOffer | null> {
  try {
    return await invoke<CleanupOffer>("cleanup_plan");
  } catch (error) {
    return error === "rescan" || error === "other_user" ? error : null;
  }
}

/**
 * Sends the chosen items of the offer made in `generation` to the Recycle Bin; null if it could not
 * run (for example, a new scan started since).
 */
export async function recycleItems(
  generation: number,
  ids: number[],
): Promise<Outcome | null> {
  try {
    return await invoke<Outcome>("recycle_items", { generation, ids });
  } catch {
    return null;
  }
}

/** Calls `onProgress` while a clean-up runs; the result stops listening. */
export function onCleanupProgress(
  onProgress: (progress: CleanupProgress) => void,
): Promise<UnlistenFn> {
  return listen<CleanupProgress>("cleanup-progress", (event) =>
    onProgress(event.payload),
  );
}

/** Stops the running clean-up after the item it is on. */
export async function cancelCleanup(): Promise<void> {
  await invoke("cancel_cleanup");
}

/** Opens the Recycle Bin in Windows; false if it could not. */
export async function openRecycleBin(): Promise<boolean> {
  try {
    return await invoke<boolean>("open_recycle_bin");
  } catch {
    return false;
  }
}

/** Everything in the groups that are ticked by default. */
export function initialSelection(groups: CleanupGroup[]): Set<number> {
  return new Set(groups.filter((g) => g.on_by_default).flatMap((g) => g.ids));
}

/** The selection with the whole group in or out. */
export function setGroup(
  selected: Set<number>,
  group: CleanupGroup,
  on: boolean,
): Set<number> {
  const next = new Set(selected);
  for (const id of group.ids) {
    if (on) next.add(id);
    else next.delete(id);
  }
  return next;
}

/** The selection with one item in or out. */
export function setItem(
  selected: Set<number>,
  id: number,
  on: boolean,
): Set<number> {
  const next = new Set(selected);
  if (on) next.add(id);
  else next.delete(id);
  return next;
}

/** How a group stands: all of it, part of it, or none. */
export function groupState(
  selected: Set<number>,
  group: CleanupGroup,
): "all" | "some" | "none" {
  const count = group.ids.filter((id) => selected.has(id)).length;
  if (count === 0) return "none";
  return count === group.ids.length ? "all" : "some";
}

/**
 * The size and count of what is chosen. Items beyond the listed ones are only ever chosen with their
 * whole group, so their size is the group's total less the listed items.
 */
export function chosenTotal(
  selected: Set<number>,
  groups: CleanupGroup[],
): { bytes: number; count: number } {
  let bytes = 0;
  let count = 0;
  for (const group of groups) {
    const listed = new Set(group.items.map((i) => i.id));
    for (const item of group.items)
      if (selected.has(item.id)) bytes += item.bytes;
    const unlisted = group.ids.filter((id) => !listed.has(id));
    if (unlisted.length > 0 && unlisted.every((id) => selected.has(id))) {
      bytes += group.bytes - group.items.reduce((sum, i) => sum + i.bytes, 0);
    }
    count += group.ids.filter((id) => selected.has(id)).length;
  }
  return { bytes, count };
}

/**
 * The chosen items of `group` for the confirmation: up to `max` of the listed ones by name, and how
 * many more are chosen besides.
 */
export function chosenItems(
  selected: Set<number>,
  group: CleanupGroup,
  max: number,
): { shown: CleanupItem[]; more: number } {
  const chosen = group.items.filter((item) => selected.has(item.id));
  const count = group.ids.filter((id) => selected.has(id)).length;
  const shown = chosen.slice(0, max);
  return { shown, more: count - shown.length };
}
