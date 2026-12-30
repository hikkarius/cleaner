import { invoke } from "@tauri-apps/api/core";
import type { Outcome } from "./cleanup";
import { REFUSALS, type Refusal } from "./pick";
import type { ScanSummary } from "./scan";

/** One thing of a list that can be marked, as the Rust side names it. */
export type Marked = { folders: string[]; name: string; is_folder: boolean; bytes: number };

export const pathOf = (thing: { folders: string[]; name: string }) => [...thing.folders, thing.name].join("\\");

/** Why a thing can't be marked together with others; empty when it can. */
export function whyNotMarked(thing: { refusal: Refusal | null; personal: unknown }): string {
  if (thing.refusal) return REFUSALS[thing.refusal];
  return thing.personal ? "Це особисте: переглянь і прибирай по одному, через кнопку з трьома крапками." : "";
}

/** The things marked in one list. They stay marked while the list is filtered or another screen is open. */
export class Marks {
  /** Whether the person marks things now, so the list shows its checkboxes. */
  on = $state(false);
  things = $state.raw<Marked[]>([]);
  bytes = $derived(this.things.reduce((sum, thing) => sum + thing.bytes, 0));
  #paths = $derived(new Set(this.things.map(pathOf)));

  has(thing: { folders: string[]; name: string }): boolean {
    return this.#paths.has(pathOf(thing));
  }

  set({ folders, name, is_folder, bytes }: Marked, on: boolean) {
    const thing = { folders, name, is_folder, bytes };
    const others = this.things.filter((other) => pathOf(other) !== pathOf(thing));
    this.things = on ? [...others, thing] : others;
  }

  /** Forgets the marks on what is gone: the things at `paths` below the scanned root, and all in them. */
  drop(paths: string[]) {
    const gone = (path: string) => paths.some((p) => path === p || path.startsWith(`${p}\\`));
    this.things = this.things.filter((thing) => !gone(pathOf(thing)));
  }

  clear() {
    this.things = [];
  }

  /** Starts or ends the marking; no mark stays where it can't be seen. */
  turn(on: boolean) {
    this.on = on;
    if (!on) this.clear();
  }
}

/** What came of moving marked things: `gone` are the paths below the scanned root of those that went. */
export type Moved = { outcome: Outcome; remaining: Partial<ScanSummary>; gone: string[] };

/** Sends the marked things to the Recycle Bin; null if it could not run. */
export async function recycleMarked(root: string, things: Marked[]): Promise<Moved | null> {
  try {
    const { outcome, remaining } = await invoke<Omit<Moved, "gone">>("recycle_marked", {
      things: things.map(({ folders, name }) => ({ folders, name })),
    });
    // They go in this order, so those not reached are the last ones.
    const reached = things.slice(0, things.length - outcome.not_reached).map(pathOf);
    const start = root.replace(/\\$/, "");
    const stayed = new Set(outcome.left.map((left) => left.path));
    return { outcome, remaining, gone: reached.filter((path) => !stayed.has(`${start}\\${path}`)) };
  } catch {
    return null;
  }
}
