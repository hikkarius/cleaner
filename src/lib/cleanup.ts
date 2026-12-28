import { invoke } from "@tauri-apps/api/core";

type CleanupItem = {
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

/** What came of a clean-up, as the Rust core's `clean::Outcome`. */
export type Outcome = { recycled: number; recycled_bytes: number; skipped: number };

/** What the last scan found that can be cleaned; null if there is no scan or it failed. */
export async function loadCleanup(): Promise<CleanupGroup[] | null> {
  try {
    return await invoke<CleanupGroup[]>("cleanup_plan");
  } catch {
    return null;
  }
}

/** Sends the chosen items to the Recycle Bin; null if it could not run (for example, no plan). */
export async function recycleItems(ids: number[]): Promise<Outcome | null> {
  try {
    return await invoke<Outcome>("recycle_items", { ids });
  } catch {
    return null;
  }
}

/** Everything in the groups that are ticked by default. */
export function initialSelection(groups: CleanupGroup[]): Set<number> {
  return new Set(groups.filter((g) => g.on_by_default).flatMap((g) => g.ids));
}

/** The selection with the whole group in or out. */
export function setGroup(selected: Set<number>, group: CleanupGroup, on: boolean): Set<number> {
  const next = new Set(selected);
  for (const id of group.ids) {
    if (on) next.add(id);
    else next.delete(id);
  }
  return next;
}

/** The selection with one item in or out. */
export function setItem(selected: Set<number>, id: number, on: boolean): Set<number> {
  const next = new Set(selected);
  if (on) next.add(id);
  else next.delete(id);
  return next;
}

/** How a group stands: all of it, part of it, or none. */
export function groupState(selected: Set<number>, group: CleanupGroup): "all" | "some" | "none" {
  const count = group.ids.filter((id) => selected.has(id)).length;
  if (count === 0) return "none";
  return count === group.ids.length ? "all" : "some";
}

/**
 * The size and count of what is chosen. Items beyond the listed ones are only ever chosen with their
 * whole group, so their size is the group's total less the listed items.
 */
export function chosenTotal(selected: Set<number>, groups: CleanupGroup[]): { bytes: number; count: number } {
  let bytes = 0;
  let count = 0;
  for (const group of groups) {
    const listed = new Set(group.items.map((i) => i.id));
    for (const item of group.items) if (selected.has(item.id)) bytes += item.bytes;
    const unlisted = group.ids.filter((id) => !listed.has(id));
    if (unlisted.length > 0 && unlisted.every((id) => selected.has(id))) {
      bytes += group.bytes - group.items.reduce((sum, i) => sum + i.bytes, 0);
    }
    count += group.ids.filter((id) => selected.has(id)).length;
  }
  return { bytes, count };
}
