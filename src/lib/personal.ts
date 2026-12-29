import { invoke } from "@tauri-apps/api/core";
import { count } from "./format";
import type { Opened } from "./opened";
import type { Refusal } from "./pick";

/** What a personal folder is about, as the Rust core's `personal::Theme`. */
export type Theme = "study" | "tutoring" | "work" | "documents" | "media" | "other";

export type Counts = { documents: number; tables: number; slides: number; photos: number; videos: number };

export type PersonalFolder = {
  folders: string[];
  name: string;
  bytes: number;
  in_cloud: number;
  counts: Counts;
  /** Only the files straight in it: the folders inside have rows of their own. */
  loose: boolean;
  opened: Opened | null;
  refusal: Refusal | null;
};

export type Group = { theme: Theme; bytes: number; in_cloud: number; counts: Counts; folders: PersonalFolder[] };

/** The word, the picture and the colour (a CSS variable) of each theme, in the order of the screen. */
export const THEMES: Record<Theme, { label: string; icon: string; colour: string }> = {
  study: { label: "Навчання", icon: "study", colour: "games" },
  tutoring: { label: "Репетиторство", icon: "people", colour: "files" },
  work: { label: "Робота й проєкти", icon: "work", colour: "cache" },
  documents: { label: "Документи й таблиці", icon: "file", colour: "programs" },
  media: { label: "Фото й відео", icon: "photo", colour: "video" },
  other: { label: "Інші мої папки", icon: "folder", colour: "other" },
};

/** The personal folders of the last scan; null if they could not be read. */
export async function loadPersonal(): Promise<Group[] | null> {
  try {
    return await invoke<Group[]>("personal_folders");
  } catch {
    return null;
  }
}

/** The theme of a thing, if it is personal or something personal is in it. */
export async function themeOf(target: { folders: string[]; name: string }): Promise<Theme | null> {
  try {
    return await invoke<Theme | null>("personal_theme", { folders: target.folders, name: target.name });
  } catch {
    return null; // the core still refuses to move something personal that was not looked through
  }
}

/** Moves a folder to `theme`, or with null takes it out of the personal ones; false if it failed. */
export async function setPersonal(folder: { folders: string[]; name: string }, theme: Theme | null): Promise<boolean> {
  try {
    await invoke("set_personal", { folders: folder.folders, name: folder.name, theme });
    return true;
  } catch {
    return false;
  }
}

/** Adds the folder at `folders`; its theme, or in words why it can't be added. */
export async function addPersonal(folders: string[]): Promise<{ theme: Theme } | { why: string }> {
  try {
    return { theme: await invoke<Theme>("add_personal", { folders }) };
  } catch (error) {
    if (error === "not_yours") return { why: "Цю папку додати не можна: вона не лише твоя, або це Windows чи програма." };
    return { why: "Не вдалося додати папку. Спробуй ще раз." };
  }
}

/** Lets the person choose a folder: its names from the scanned root, null if they closed the window, or why not. */
export async function chooseFolder(): Promise<string[] | null | { why: string }> {
  try {
    return await invoke<string[] | null>("choose_folder");
  } catch (error) {
    if (error === "elsewhere") return { why: "Цієї папки немає в скануванні. Проскануй її диск і спробуй знову." };
    return { why: "Windows не відкрила вибір папки." };
  }
}

/** "312 документів · 18 таблиць", only what there is. */
export function countsLine(counts: Counts): string {
  const parts: [number, string][] = [
    [counts.documents, count(counts.documents, "документ", "документи", "документів")],
    [counts.tables, count(counts.tables, "таблиця", "таблиці", "таблиць")],
    [counts.slides, count(counts.slides, "презентація", "презентації", "презентацій")],
    [counts.photos, `${counts.photos.toLocaleString("uk-UA")} фото`],
    [counts.videos, `${counts.videos.toLocaleString("uk-UA")} відео`],
  ];
  return parts
    .filter(([n]) => n > 0)
    .map(([, text]) => text)
    .join(" · ");
}

export const foldersCount = (n: number) => count(n, "папка", "папки", "папок");

/** The names Windows gives its main folders on the disk, in the words Explorer shows. */
const KNOWN: Record<string, string> = {
  desktop: "Робочий стіл",
  "рабочий стол": "Робочий стіл",
  documents: "Документи",
  "документы": "Документи",
  pictures: "Зображення",
  "изображения": "Зображення",
  videos: "Відео",
  music: "Музика",
  downloads: "Завантаження",
};

const known = (name: string) => KNOWN[name.toLowerCase()] ?? name;

/** What to call the folder: its own name, or for loose files where they lie. */
export function folderTitle(folder: PersonalFolder): string {
  return folder.loose ? `Файли просто тут: ${known(folder.name)}` : folder.name;
}

/** Where it lies, short: "OneDrive › Робочий стіл"; `root` is the scanned drive. */
export function placeLine(root: string, folders: string[]): string {
  const inside = folders[0]?.toLowerCase() === "users" ? folders.slice(2) : folders;
  if (inside.length === 0) return folders.length === 0 ? `Диск ${root.slice(0, 2)}` : "Моя папка";
  return inside.map(known).join(" › ");
}
