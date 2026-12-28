import { describe, expect, it } from "vitest";
import { formatBytes } from "./format";

const GB = 1024 ** 3;

describe("formatBytes", () => {
  it("shows bytes as whole numbers", () => {
    expect(formatBytes(0)).toBe("0 Б");
    expect(formatBytes(512)).toBe("512 Б");
  });

  it("uses a comma and one decimal below 100", () => {
    expect(formatBytes(1536)).toBe("1,5 КБ");
    expect(formatBytes(14.2 * GB)).toBe("14,2 ГБ");
  });

  it("drops the decimal at 100 and above", () => {
    expect(formatBytes(412 * GB)).toBe("412 ГБ");
  });

  it("drops a trailing ,0", () => {
    expect(formatBytes(2 * GB)).toBe("2 ГБ");
  });

  it("moves to the next unit at 1024", () => {
    expect(formatBytes(1024 * GB)).toBe("1 ТБ");
  });

  it("never shows 1024 of a unit after rounding", () => {
    expect(formatBytes(1023.95 * 1024)).toBe("1 МБ");
  });

  it("treats a negative value as zero", () => {
    expect(formatBytes(-5)).toBe("0 Б");
  });
});
