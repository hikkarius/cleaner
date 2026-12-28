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
  system: { colour: "#5b2d33", label: "Windows" },
  programs: { colour: "#2e3566", label: "Програми" },
  games: { colour: "#4b2f66", label: "Ігри" },
  video: { colour: "#6b2c4a", label: "Відео" },
  music: { colour: "#5e2a5c", label: "Музика" },
  pictures: { colour: "#5c4a1f", label: "Фото" },
  documents: { colour: "#23456b", label: "Документи" },
  archives: { colour: "#3d5220", label: "Архіви й образи" },
  installers: { colour: "#5c3a1f", label: "Інсталятори" },
  cache: { colour: "#1f4e52", label: "Кеші" },
  temp: { colour: "#1d4a5c", label: "Тимчасове" },
  personal: { colour: "#2f3a4a", label: "Твої файли" },
  other: { colour: "#2a2f3a", label: "Інше" },
};
