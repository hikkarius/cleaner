import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { without, type Found } from "./duplicates";
import type { CleanupProgress } from "./cleanup";

/** The search for equal files and what it found; it outlives the screen that shows it. */
export class DuplicateSearch {
  running = $state(false);
  failed = $state(false);
  progress = $state<CleanupProgress | null>(null);
  found = $state<Found | null>(null);
  /** Full paths of the copies the person marked. */
  chosen = $state(new Set<string>());
  /** Goes up with every scan, so an answer about an older scan is dropped. */
  #scan = 0;

  async start() {
    const scan = this.#scan;
    this.reset();
    this.#scan = scan;
    this.running = true;
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<CleanupProgress>("duplicates-progress", (event) => (this.progress = event.payload));
      const found = await invoke<Found>("find_duplicates");
      if (scan === this.#scan) this.found = found;
    } catch (error) {
      if (scan === this.#scan) this.failed = error !== "stopped";
    } finally {
      unlisten?.();
      if (scan === this.#scan) this.running = false;
    }
  }

  async stop() {
    await invoke("cancel_duplicates");
  }

  /** A new scan has started: everything found before is out of date. */
  reset() {
    this.#scan += 1;
    this.running = false;
    this.failed = false;
    this.progress = null;
    this.found = null;
    this.chosen = new Set();
  }

  /** Forgets files that went to the Recycle Bin. */
  drop(paths: string[]) {
    if (!this.found) return;
    this.found = without(this.found, paths);
    this.chosen = new Set([...this.chosen].filter((path) => !paths.includes(path)));
  }
}
