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

/** The mark on a row. What the program only guesses at says so in its own words ("Схоже, …"). */
export function safetyLabel({ safety, what }: Class): string {
  return safety === "unknown" && what.startsWith("Схоже") ? "Здогад" : SAFETY_LABELS[safety];
}
