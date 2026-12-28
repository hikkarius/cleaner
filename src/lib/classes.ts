/** How safe it is to clean, as the Rust core's `classify::Safety`. */
export type Safety = "safe" | "review" | "keep" | "unknown";

/** What kind of thing it is, as the Rust core's `classify::Kind`. */
export type Kind =
  | "system"
  | "programs"
  | "games"
  | "video"
  | "music"
  | "pictures"
  | "documents"
  | "archives"
  | "installers"
  | "cache"
  | "temp"
  | "personal"
  | "other";

/** What a file or folder is, in plain words, and how safe it is to clean. */
export type Class = { kind: Kind; safety: Safety; what: string };

export const SAFETY_LABELS: Record<Safety, string> = {
  safe: "Можна прибрати",
  review: "Подивись сам",
  keep: "Не чіпати",
  unknown: "Невідомо",
};

/** The map's colour and the legend's word for each kind: quiet tones that keep white text readable. */
export const KINDS: Record<Kind, { colour: string; label: string }> = {
  system: { colour: "#7f2d2d", label: "Windows" },
  installers: { colour: "#8a4b1f", label: "Інсталятори" },
  pictures: { colour: "#7a6a1f", label: "Фото" },
  archives: { colour: "#4a6b1f", label: "Архіви й образи" },
  cache: { colour: "#1f6b4f", label: "Кеші" },
  temp: { colour: "#1f6370", label: "Тимчасове" },
  documents: { colour: "#1f4f7a", label: "Документи" },
  programs: { colour: "#34397f", label: "Програми" },
  games: { colour: "#4f2f8a", label: "Ігри" },
  video: { colour: "#7a2f7a", label: "Відео" },
  music: { colour: "#9a3560", label: "Музика" },
  personal: { colour: "#46505f", label: "Твої файли" },
  other: { colour: "#33363d", label: "Інше" },
};

/** The one tile that gathers the many small entries of a folder. */
export const REST = { colour: "#1c1f25", label: "Дрібні записи разом" };
