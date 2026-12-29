import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** What Windows updates left behind, as the Rust core's `leftovers::Store`. */
type Store = { bytes: number; old_bytes: number; recommended: boolean };

type Failure = "no_rights" | "restart" | "failed";

const FAILURES: Record<Failure, string> = {
  no_rights: "Потрібні права адміністратора: увімкни швидкий режим.",
  restart: "Windows чекає на перезавантаження після оновлення. Перезавантаж комп'ютер і спробуй знову.",
  failed: "Windows не впоралась. Спробуй пізніше.",
};

/** Looking and cleaning take minutes, so this outlives the screen that shows it. */
export class Leftovers {
  looking = $state(false);
  cleaning = $state(false);
  /** Percent done while cleaning. */
  percent = $state(0);
  store = $state<Store | null>(null);
  /** What the last clean-up freed. */
  freed = $state<number | null>(null);
  problem = $state("");

  async look() {
    this.problem = "";
    this.looking = true;
    try {
      this.store = await invoke<Store>("look_at_leftovers");
    } catch (error) {
      this.#fail(error);
    } finally {
      this.looking = false;
    }
  }

  async clean() {
    const before = this.store?.bytes ?? 0;
    this.problem = "";
    this.percent = 0;
    this.cleaning = true;
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<number>("leftovers-progress", (event) => (this.percent = event.payload));
      this.store = await invoke<Store>("clean_leftovers");
      this.freed = Math.max(0, before - this.store.bytes);
    } catch (error) {
      this.#fail(error);
    } finally {
      unlisten?.();
      this.cleaning = false;
    }
  }

  #fail(error: unknown) {
    this.problem = FAILURES[error as Failure] ?? FAILURES.failed;
  }
}
