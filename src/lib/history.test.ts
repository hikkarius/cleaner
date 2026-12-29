import { describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { formatWhen, loadPast, things, times } = await import("./history");

describe("loadPast", () => {
  it("returns null when it can't be read", async () => {
    const past = { bytes: 0, times: 0, records: [] };
    invoke.mockResolvedValueOnce(past);
    await expect(loadPast()).resolves.toEqual(past);
    invoke.mockRejectedValueOnce("failed");
    await expect(loadPast()).resolves.toBeNull();
  });
});

describe("formatWhen", () => {
  const now = new Date(2026, 0, 1, 12, 0);
  const at = (...date: [number, number, number, number, number]) => new Date(...date).getTime() / 1000;

  it("names today and yesterday, over a new year too", () => {
    expect(formatWhen(at(2026, 0, 1, 9, 5), now)).toMatch(/^сьогодні, 0?9:05$/);
    expect(formatWhen(at(2025, 11, 31, 23, 50), now)).toBe("вчора, 23:50");
    expect(formatWhen(at(2025, 11, 30, 23, 50), now)).toMatch(/^30 груд. 2025 р., 23:50$/);
  });
});

describe("Ukrainian counts", () => {
  it("picks the form of the word", () => {
    expect([1, 3, 5, 11, 21, 22].map(times)).toEqual(["1 раз", "3 рази", "5 разів", "11 разів", "21 раз", "22 рази"]);
    expect([1, 4, 12].map(things)).toEqual(["1 річ", "4 речі", "12 речей"]);
  });
});
