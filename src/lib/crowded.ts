import { invoke } from "@tauri-apps/api/core";
import type { Refusal } from "./pick";

/** A folder with thousands of small files, as the Rust core's `crowded::Crowded`. */
export type Crowded = {
  folders: string[];
  name: string;
  /** The small files in it, less those of crowded folders deeper in it. */
  small_files: number;
  small_bytes: number;
  /** Everything in it. */
  bytes: number;
  what: string;
  refusal: Refusal | null;
};

/** The fullest folders first; null if they could not be found out. */
export async function loadCrowded(): Promise<Crowded[] | null> {
  try {
    return await invoke<Crowded[]>("crowded_folders");
  } catch {
    return null;
  }
}
