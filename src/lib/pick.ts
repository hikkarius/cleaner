import { invoke } from "@tauri-apps/api/core";
import { WHY, type Why } from "./cleanup";
import type { ScanSummary } from "./scan";

/** Why a thing can't be sent to the Recycle Bin by hand, as the Rust core's `pick::Refusal`. */
export type Refusal =
  | "protected"
  | "program"
  | "project"
  | "holds_program"
  | "main_folder"
  | "other_profile"
  | "cloud"
  | "game";

/** One thing of the last scan that the person asked about. */
export type Target = {
  /** Folder names from the scanned root down to its folder. */
  folders: string[];
  name: string;
  is_folder: boolean;
  bytes: number;
  refusal: Refusal | null;
  /** What it is, in plain words. */
  what: string;
};

/** Where the menu opens: the person's pointer, or the button they pressed. */
export type At = { x: number; y: number };

export const REFUSALS: Record<Refusal, string> = {
  protected: "Захищено: це Windows, програми або їхні дані.",
  program: "Лежить у папці програми, тож звідси не прибирається. Саму програму видаляй через Параметри → Програми.",
  project: "Це частина проєкту з кодом. Без неї він може не запуститися.",
  holds_program: "Усередині є програма або проєкт із кодом. Відкрий папку й прибирай окремі речі.",
  main_folder: "Це основна папка. Прибрати можна окремі речі всередині.",
  other_profile: "Це файли іншого користувача.",
  cloud: "Це OneDrive: звідси файл зник би і з хмари. Видаляй його через Провідник.",
  game: "Гру видаляй через її лаунчер, наприклад Steam.",
};

type Remaining = Pick<ScanSummary, "bytes" | "in_cloud" | "file_count" | "folder_count" | "categories">;

/** What came of moving one thing; `at` is its time in the history, by which it can be put back. */
type EntryMoved = { at: number | null; remaining: Remaining };

/** Sends one thing to the Recycle Bin: what the disk holds after that, or why it stayed. */
export async function recycleEntry(target: Target, reviewed: boolean): Promise<EntryMoved | string> {
  try {
    return await invoke<EntryMoved>("recycle_entry", { folders: target.folders, name: target.name, reviewed });
  } catch (error) {
    if (error === "personal") return "Це особисте. Відкрий, переглянь і спробуй знову.";
    if (error === "other_user") return "Програма працює від імені іншого облікового запису, тож прибирання вимкнене.";
    if (typeof error === "string" && error in WHY) return `Лишилось на місці. ${WHY[error as Why]}.`;
    return "Не вдалося. Проскануй диск ще раз і спробуй знову.";
  }
}

/** Shows the thing in Windows Explorer; false if it could not. */
export async function showInExplorer(target: Target): Promise<boolean> {
  try {
    return await invoke<boolean>("show_in_explorer", { folders: target.folders, name: target.name });
  } catch {
    return false;
  }
}

/** Opens a folder in Windows Explorer; false if it could not. */
export async function openFolder(folder: { folders: string[]; name: string }): Promise<boolean> {
  try {
    return await invoke<boolean>("open_folder", { folders: folder.folders, name: folder.name });
  } catch {
    return false;
  }
}

/** Whether the program opens files with this name: only what shows something, never a program. */
export async function canOpen(name: string): Promise<boolean> {
  try {
    return await invoke<boolean>("can_open", { name });
  } catch {
    return false;
  }
}

/** Opens a file in the person's own program for it; false if it could not. */
export async function openFile(file: { folders: string[]; name: string }): Promise<boolean> {
  try {
    return await invoke<boolean>("open_file", { folders: file.folders, name: file.name });
  } catch {
    return false;
  }
}

/** The menu's corner, moved so that all of it stays inside the window. */
export function menuPlace(at: At, menu: { w: number; h: number }, screen: { w: number; h: number }): At {
  const EDGE = 8;
  const fit = (from: number, size: number, room: number) => Math.max(EDGE, Math.min(from, room - size - EDGE));
  return { x: fit(at.x, menu.w, screen.w), y: fit(at.y, menu.h, screen.h) };
}
