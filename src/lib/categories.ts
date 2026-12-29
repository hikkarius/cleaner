import type { Kind } from "./classes";

/** A group on the overview, as the Rust core's `categories::Category`. */
export type Category = "games" | "video" | "programs" | "windows" | "files" | "archives" | "cache" | "other";

export type CategoryTotal = { category: Category; bytes: number; files: number };

/** The word and the picture of each group; its colour is the CSS variable of the same name. */
export const CATEGORIES: Record<Category, { label: string; icon: string }> = {
  games: { label: "Ігри", icon: "game" },
  video: { label: "Відео", icon: "video" },
  programs: { label: "Програми", icon: "app" },
  windows: { label: "Windows", icon: "windows" },
  files: { label: "Фото, документи, музика", icon: "file" },
  archives: { label: "Архіви й інсталятори", icon: "archive" },
  cache: { label: "Кеші й тимчасове", icon: "spark" },
  other: { label: "Інше", icon: "other" },
};

const OF_KIND: Record<Kind, Category> = {
  games: "games",
  video: "video",
  programs: "programs",
  system: "windows",
  pictures: "files",
  documents: "files",
  music: "files",
  archives: "archives",
  installers: "archives",
  cache: "cache",
  temp: "cache",
  personal: "other",
  other: "other",
};

/** The group a kind belongs to, as the core's `Category::of`. */
export function categoryOf(kind: Kind): Category {
  return OF_KIND[kind];
}
