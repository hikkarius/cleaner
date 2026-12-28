import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
const listen = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

const { startScan, cancelScan, onScanProgress, failureMessage, formatDuration } = await import("./scan");

afterEach(() => {
  invoke.mockReset();
  listen.mockReset();
});

const summary = {
  root: "C:\\",
  bytes: 22,
  file_count: 3,
  folder_count: 3,
  skipped: 0,
  elapsed_ms: 1400,
  largest: [{ name: "docs", bytes: 12, is_folder: true }],
};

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
