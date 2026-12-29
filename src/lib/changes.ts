import { invoke } from "@tauri-apps/api/core";
import { formatBytes } from "./format";

/** One folder that grew or shrank, as the Rust core's `changes::Change`. */
type Change = {
  /** Folder names from the scanned root down to the folder itself; empty for files right on the drive. */
  folders: string[];
  /** How much it grew; below zero when it shrank. */
  by: number;
  bytes: number;
  gone: boolean;
};

export type Changes = { since: number; by: number; folders: Change[] };

/** Less than this in all is no news. */
const NEWS = 100 * 1024 ** 2;

/** What changed since an earlier scan; null when there is nothing to compare with. */
export async function loadChanges(): Promise<Changes | null> {
  try {
    return await invoke<Changes | null>("what_changed");
  } catch {
    return null;
  }
}

/** "+8,2 ГБ" or "−1,3 ГБ". */
export const signed = (by: number) => `${by < 0 ? "−" : "+"}${formatBytes(Math.abs(by))}`;

/** The heading, around the amount: "З 22 грудня стало на … більше". */
export function newsLine(changes: Changes): { before: string; amount: string; after: string } {
  const day = new Intl.DateTimeFormat("uk-UA", { day: "numeric", month: "long" }).format(new Date(changes.since * 1000));
  if (Math.abs(changes.by) < NEWS) return { before: `З ${day} разом майже без змін, але всередині так:`, amount: "", after: "" };
  return { before: `З ${day} стало на`, amount: formatBytes(Math.abs(changes.by)), after: changes.by > 0 ? "більше" : "менше" };
}
