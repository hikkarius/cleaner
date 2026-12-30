import { describe, expect, it } from "vitest";
import { folderOpenedLine, formatAgo, openedLine } from "./opened";

const NOW = 1_800_000_000;
const DAY = 86_400;

describe("formatAgo", () => {
  it("says it roughly, in short forms", () => {
    expect(formatAgo(NOW - 60, NOW)).toBe("сьогодні");
    expect(formatAgo(NOW - DAY - 10, NOW)).toBe("учора");
    expect(formatAgo(NOW - 5 * DAY, NOW)).toBe("5 дн. тому");
    expect(formatAgo(NOW - 92 * DAY, NOW)).toBe("3 міс. тому");
    expect(formatAgo(NOW - 360 * DAY, NOW)).toBe("11 міс. тому");
    expect(formatAgo(NOW - 800 * DAY, NOW)).toBe("2 р. тому");
  });

  it("counts days of the calendar, not spans of 24 hours", () => {
    const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 30).getTime() / 1000;
    expect(formatAgo(at(29, 23), at(30, 19))).toBe("учора");
    expect(formatAgo(at(28, 22), at(30, 19))).toBe("2 дн. тому");
    expect(formatAgo(at(30, 0), at(30, 23))).toBe("сьогодні");
  });

  it("treats a date ahead of the clock as today", () => {
    expect(formatAgo(NOW + DAY, NOW)).toBe("сьогодні");
  });
});

describe("openedLine", () => {
  it("names where the date came from", () => {
    expect(openedLine({ at: NOW - 5 * DAY, source: "recent" }, null, NOW)).toBe(
      "відкривали приблизно 5 дн. тому (за списком нещодавніх файлів)",
    );
    expect(openedLine({ at: NOW - 5 * DAY, source: "prefetch" }, null, NOW)).toMatch(/^програму з такою назвою запускали/);
    expect(openedLine({ at: NOW - 5 * DAY, source: "access" }, null, NOW)).toMatch(/доступу/);
  });

  it("falls back to the last change, then to nothing", () => {
    expect(openedLine(null, NOW, NOW)).toMatch(/^змінено /);
    expect(openedLine(null, null, NOW)).toBe("");
  });
});

describe("folderOpenedLine", () => {
  it("says something inside was opened, not the folder itself", () => {
    expect(folderOpenedLine({ at: NOW - DAY - 1, source: "recent" }, NOW)).toBe("щось у ній відкривали приблизно учора");
    expect(folderOpenedLine(null, NOW)).toBe("");
  });
});
