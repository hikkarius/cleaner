import { beforeEach, describe, expect, it, vi } from "vitest";
import { leftLine, outlook, savedScan, saveScan } from "./last-scan";
import type { ScanSummary } from "./scan";

const summary: ScanSummary = {
  root: "C:\\",
  bytes: 10,
  in_cloud: 0,
  file_count: 1000,
  folder_count: 10,
  skipped: 0,
  elapsed_ms: 40_000,
  method: "walk",
  categories: [{ category: "video", bytes: 10, files: 1 }],
};
const progress = (files: number) => ({ files, folders: 1, bytes: 1, skipped: 0 });

describe("the last scan", () => {
  let store: Record<string, string>;
  beforeEach(() => {
    store = {};
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => store[key] ?? null,
      setItem: (key: string, value: string) => (store[key] = value),
    });
  });

  it("is kept for each drive", () => {
    saveScan(summary, 7);
    expect(savedScan("c:\\")).toEqual({ at: 7, summary });
    expect(savedScan("D:\\")).toBeNull();
  });

  it("is passed over when it can't be read", () => {
    for (const broken of ["{", "{}", '{"at":7,"summary":{"categories":[{"category":"gone","bytes":1}]}}']) {
      store["scan C:\\"] = broken;
      expect(savedScan("C:\\")).toBeNull();
    }
  });
});

describe("outlook", () => {
  const last = { at: 7, summary };

  it("goes by the files of the scan before", () => {
    expect(outlook(last, progress(250), false, 5000)).toEqual({ share: 0.25, seconds: 15 });
    expect(outlook(last, null, false, 100)).toEqual({ share: 0, seconds: null });
    expect(outlook(last, progress(5000), false, 5000)?.share).toBe(0.99);
  });

  it("goes by the time in the fast mode, and compares only like with like", () => {
    const fast = { at: 7, summary: { ...summary, method: "fast" as const } };
    expect(outlook(fast, null, true, 20_000)).toEqual({ share: 0.5, seconds: 20 });
    expect(outlook(fast, progress(10), false, 5000)).toBeNull();
    expect(outlook(null, progress(10), false, 5000)).toBeNull();
  });

  it("says it in words", () => {
    expect([null, 3, 12, 50, 58, 200].map(leftLine)).toEqual([
      "",
      "Ще кілька секунд",
      "Ще приблизно 20 секунд",
      "Ще приблизно 50 секунд",
      "Ще приблизно 1 хв",
      "Ще приблизно 3 хв",
    ]);
  });
});
