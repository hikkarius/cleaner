import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
const listen = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

const { startScan, cancelScan, onScanProgress, failureMessage, formatDuration, loadEntries, loadBiggestFiles, joinPath, formatDate, cloudNote } =
  await import("./scan");

afterEach(() => {
  invoke.mockReset();
  listen.mockReset();
});

const summary = {
  root: "C:\\",
  bytes: 22,
  in_cloud: 0,
  file_count: 3,
  folder_count: 3,
  skipped: 0,
  elapsed_ms: 1400,
  method: "walk" as const,
  categories: [{ category: "video" as const, bytes: 10, files: 1 }],
};

describe("cloudNote", () => {
  const GB = 1024 ** 3;

  it("says what is only in the cloud", () => {
    expect(cloudNote({ bytes: 5, in_cloud: 0 })).toBe("");
    expect(cloudNote({ bytes: 0, in_cloud: 2 * GB })).toBe("лише в хмарі: 2 ГБ");
    expect(cloudNote({ bytes: 5, in_cloud: 2 * GB })).toBe("ще 2 ГБ лише в хмарі");
  });
});

describe("startScan", () => {
  it("passes the root and returns the summary", async () => {
    invoke.mockResolvedValue(summary);
    await expect(startScan("C:\\")).resolves.toEqual({ ok: true, summary });
    expect(invoke).toHaveBeenCalledWith("start_scan", { root: "C:\\" });
  });

  it("keeps the core's known failure codes", async () => {
    invoke.mockRejectedValue("cancelled");
    await expect(startScan("C:\\")).resolves.toEqual({ ok: false, failure: "cancelled" });
  });

  it("treats anything else as a failed scan", async () => {
    invoke.mockRejectedValue(new Error("no Tauri"));
    await expect(startScan("C:\\")).resolves.toEqual({ ok: false, failure: "failed" });
  });
});

describe("cancel and progress", () => {
  it("asks the core to cancel", async () => {
    invoke.mockResolvedValue(undefined);
    await cancelScan();
    expect(invoke).toHaveBeenCalledWith("cancel_scan");
  });

  it("hands each progress event's payload over", async () => {
    const seen: unknown[] = [];
    listen.mockImplementation(async (_name: string, handler: (e: { payload: unknown }) => void) => {
      handler({ payload: { files: 1, folders: 1, bytes: 5, skipped: 0 } });
      return () => {};
    });
    await onScanProgress((p) => seen.push(p));
    expect(listen.mock.calls[0][0]).toBe("scan-progress");
    expect(seen).toEqual([{ files: 1, folders: 1, bytes: 5, skipped: 0 }]);
  });
});

describe("words for the window", () => {
  it("explains every failure in Ukrainian", () => {
    expect(failureMessage("cancelled")).toBe("Сканування зупинено.");
    expect(failureMessage("busy")).toContain("інше сканування");
  });

  it("formats how long the scan took", () => {
    expect(formatDuration(1400)).toBe("1,4 с");
    expect(formatDuration(125_000)).toBe("2 хв 05 с");
  });
});

describe("browsing the last scan", () => {
  it("asks for one folder by its path", async () => {
    const listing = { bytes: 22, entries: [], hidden_count: 0, hidden_bytes: 0 };
    invoke.mockResolvedValue(listing);
    await expect(loadEntries(["docs", "deep"])).resolves.toEqual(listing);
    expect(invoke).toHaveBeenCalledWith("folder_entries", { path: ["docs", "deep"] });
  });

  it("returns null when the folder is gone", async () => {
    invoke.mockRejectedValue("not_found");
    await expect(loadEntries(["nope"])).resolves.toBeNull();
  });

  it("asks for the biggest files, empty on failure", async () => {
    const found = { files: [], untouchable_count: 2, untouchable_bytes: 10 };
    invoke.mockResolvedValue(found);
    await expect(loadBiggestFiles("video", "а", false)).resolves.toEqual(found);
    expect(invoke).toHaveBeenCalledWith("biggest_files", { only: "video", named: "а", all: false });
    invoke.mockRejectedValue("no_scan");
    await expect(loadBiggestFiles(null, "", true)).resolves.toMatchObject({ files: [], untouchable_count: 0 });
  });

  it("joins a Windows path", () => {
    expect(joinPath("C:\\", ["Users", "Artur"])).toBe("C:\\Users\\Artur");
    expect(joinPath("C:\\", [])).toBe("C:\\");
    expect(joinPath("D:\\Video", ["2024"])).toBe("D:\\Video\\2024");
  });

  it("formats a change date in Ukrainian, empty when unknown", () => {
    expect(formatDate(null)).toBe("");
    expect(formatDate(Date.UTC(2025, 2, 12, 12) / 1000)).toMatch(/12 бер.* 2025/);
  });
});
