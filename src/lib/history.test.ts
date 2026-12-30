import { describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { backLine, formatWhen, loadInBin, loadPast, putBack, things, times } = await import("./history");

describe("loadPast", () => {
  it("returns null when it can't be read", async () => {
    const past = { bytes: 0, times: 0, records: [] };
    invoke.mockResolvedValueOnce(past);
    await expect(loadPast()).resolves.toEqual(past);
    invoke.mockRejectedValueOnce("failed");
    await expect(loadPast()).resolves.toBeNull();
  });
});

describe("putting back", () => {
  const nothing = { count: 0, bytes: 0, missing: 0, taken: 0, failed: 0, unnamed: 0 };

  it("asks by the time of the clean-up", async () => {
    invoke.mockResolvedValueOnce(nothing);
    await expect(putBack(7)).resolves.toEqual(nothing);
    expect(invoke).toHaveBeenLastCalledWith("put_back", { at: 7 });
    invoke.mockRejectedValueOnce("failed");
    await expect(putBack(7)).resolves.toBeNull();
  });

  it("knows which clean-ups are still in the Recycle Bin", async () => {
    invoke.mockResolvedValueOnce([[7, 3]]);
    expect((await loadInBin()).get(7)).toBe(3);
    invoke.mockRejectedValueOnce("failed");
    expect((await loadInBin()).size).toBe(0);
  });

  it("says what is back and what is not", () => {
    expect(backLine({ ...nothing, count: 2, bytes: 1024 ** 3 })).toMatch(/^Повернуто: 2 речі, 1 ГБ/);
    expect(backLine({ ...nothing, missing: 1200, taken: 1 })).toMatch(/немає: 1\s200\. На старому місці/);
    expect(backLine(null)).toContain("Не вдалося");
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
