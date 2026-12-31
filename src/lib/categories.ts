import type { Class, Kind } from "./classes";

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

/** The files under their groups, the group that takes the most first; the order of the files stays. */
export function byCategory<F extends { bytes: number; class: Class }>(files: F[]): { category: Category; bytes: number; files: F[] }[] {
  return (Object.keys(CATEGORIES) as Category[])
    .map((category) => {
      const own = files.filter((file) => categoryOf(file.class.kind) === category);
      return { category, bytes: own.reduce((sum, file) => sum + file.bytes, 0), files: own };
    })
    .filter((group) => group.files.length > 0)
    .sort((a, b) => b.bytes - a.bytes);
}
