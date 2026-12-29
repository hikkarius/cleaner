import { describe, expect, it } from "vitest";
import type { CategoryTotal } from "./categories";
import type { CleanupGroup } from "./cleanup";
import type { Drive } from "./drives";
import { barShares, cleanable, firstDrive, unseenBytes } from "./overview";

const drive = (root: string, kind: Drive["kind"] = "fixed"): Drive => ({
  root,
  label: "",
  kind,
  file_system: "NTFS",
  total_bytes: 200,
  free_bytes: 100,
  used_bytes: 100,
});

const totals = (...bytes: number[]): CategoryTotal[] =>
  bytes.map((b) => ({ category: "video", bytes: b, files: 1 }));

describe("firstDrive", () => {
  it("prefers C:, then a built-in drive, then any", () => {
    expect(firstDrive([drive("A:\\", "removable"), drive("D:\\"), drive("C:\\")])?.root).toBe("C:\\");
    expect(firstDrive([drive("E:\\", "removable"), drive("F:\\")])?.root).toBe("F:\\");
    expect(firstDrive([drive("E:\\", "removable")])?.root).toBe("E:\\");
    expect(firstDrive([])).toBeUndefined();
  });
});

describe("the drive's bar", () => {
  it("shows each group and what the scan did not see", () => {
    expect(barShares(drive("C:\\"), totals(60, 20))).toEqual({ groups: [30, 10], unseen: 10 });
    expect(unseenBytes(drive("C:\\"), totals(60, 20))).toBe(20);
  });

  it("never runs over the free space", () => {
    expect(barShares(drive("C:\\"), totals(300, 100))).toEqual({ groups: [37.5, 12.5], unseen: 0 });
  });

  it("is empty for a drive of no size", () => {
    expect(barShares({ ...drive("C:\\"), total_bytes: 0 }, totals(1))).toEqual({ groups: [0], unseen: 0 });
  });
});

describe("cleanable", () => {
  it("keeps what is the person's own choice apart", () => {
    const group = (bytes: number, on_by_default: boolean) => ({ bytes, on_by_default }) as CleanupGroup;
    expect(cleanable([group(3, true), group(4, true), group(5, false)])).toEqual({ safe: 7, review: 5 });
    expect(cleanable([])).toEqual({ safe: 0, review: 0 });
  });
});
