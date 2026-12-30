import { formatDate } from "./scan";

/** When something was last opened, as the Rust core's `opened::Opened`. */
export type Opened = { at: number; source: "recent" | "prefetch" | "access" };

const DAY = 24 * 60 * 60;

/** When the day of `at` began here; both in seconds since 1970. */
const midnight = (at: number) => new Date(at * 1000).setHours(0, 0, 0, 0) / 1000;

/** "сьогодні", "учора", "5 дн. тому", "3 міс. тому", "2 р. тому" (short forms need no plural endings). */
export function formatAgo(at: number, now: number): string {
  // Days of the calendar: 23:30 yesterday is not today. Rounded, as a day may last 23 or 25 hours.
  const days = Math.round((midnight(now) - midnight(at)) / DAY);
  if (days < 1) return "сьогодні";
  if (days < 2) return "учора";
  if (days < 30) return `${days} дн. тому`;
  if (days < 365) return `${Math.min(11, Math.round(days / 30.4))} міс. тому`;
  return `${Math.round(days / 365)} р. тому`;
}

const HOW: Record<Opened["source"], { verb: string; from: string }> = {
  recent: { verb: "відкривали", from: "за списком нещодавніх файлів" },
  prefetch: { verb: "програму з такою назвою запускали", from: "за записами Windows про запуски" },
  access: { verb: "відкривали", from: "за часом доступу до файлу" },
};

/**
 * The line beside a file: when it was last opened, always as a rough guess with where it came from,
 * or else when it last changed. Empty when neither is known. `now` is in seconds since 1970.
 */
export function openedLine(opened: Opened | null, modified: number | null, now: number): string {
  if (opened) {
    const how = HOW[opened.source];
    return `${how.verb} приблизно ${formatAgo(opened.at, now)} (${how.from})`;
  }
  return modified === null ? "" : `змінено ${formatDate(modified)}`;
}

/** The line beside a folder: when something inside it was last opened, or nothing. */
export function folderOpenedLine(opened: Opened | null, now: number): string {
  return opened ? `щось у ній відкривали приблизно ${formatAgo(opened.at, now)}` : "";
}
