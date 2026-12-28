import { afterEach, describe, expect, it, vi } from "vitest";
import type { Drive } from "./drives";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { loadDrives, driveLetter, driveName, usedPercent } = await import("./drives");

afterEach(() => invoke.mockReset());

const drive = (over: Partial<Drive> = {}): Drive => ({
  root: "C:\\",
  label: "",
  kind: "fixed",
  file_system: "NTFS",
  total_bytes: 200,
  free_bytes: 50,
  used_bytes: 150,
  ...over,
});

describe("loadDrives", () => {
  it("returns what the Rust core sends", async () => {
    invoke.mockResolvedValue([drive()]);
    await expect(loadDrives()).resolves.toEqual([drive()]);
    expect(invoke).toHaveBeenCalledWith("list_drives");
  });

  it("returns an empty list outside the Tauri window", async () => {
    invoke.mockRejectedValue(new Error("no Tauri"));
    await expect(loadDrives()).resolves.toEqual([]);
  });
});

describe("drive helpers", () => {
  it("shows the letter without the backslash", () => {
    expect(driveLetter(drive({ root: "D:\\" }))).toBe("D:");
  });

  it("prefers the volume's own name", () => {
    expect(driveName(drive({ label: "Дані" }))).toBe("Дані");
    expect(driveName(drive({ label: "  " }))).toBe("Локальний диск");
    expect(driveName(drive({ kind: "removable" }))).toBe("Знімний диск");
  });

  it("rounds how full the drive is", () => {
    expect(usedPercent(drive())).toBe(75);
    expect(usedPercent(drive({ total_bytes: 3, used_bytes: 2 }))).toBe(67);
    expect(usedPercent(drive({ total_bytes: 0, used_bytes: 0 }))).toBe(0);
  });
});
