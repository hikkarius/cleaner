import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const { menuPlace, recycleEntry, showInExplorer } = await import("./pick");

afterEach(() => invoke.mockReset());

const film = { folders: ["Films"], name: "a.mkv", is_folder: false, bytes: 5, refusal: null, what: "Відео." };

describe("recycleEntry", () => {
  it("names the thing by its place in the scan and returns what remains", async () => {
    const remaining = { bytes: 1, in_cloud: 0, file_count: 1, folder_count: 0, categories: [] };
    invoke.mockResolvedValue({ at: 7, remaining });
    await expect(recycleEntry(film, false)).resolves.toEqual({ at: 7, remaining });
    expect(invoke).toHaveBeenCalledWith("recycle_entry", { folders: ["Films"], name: "a.mkv", reviewed: false });
  });

  it("says why the thing stayed", async () => {
    invoke.mockRejectedValue("no_room");
    await expect(recycleEntry(film, false)).resolves.toContain("Не вміщаються в Кошик");
    invoke.mockRejectedValue("other_user");
    await expect(recycleEntry(film, false)).resolves.toContain("іншого облікового запису");
    invoke.mockRejectedValue("personal");
    await expect(recycleEntry(film, false)).resolves.toContain("особисте");
    invoke.mockRejectedValue("no_scan");
    await expect(recycleEntry(film, false)).resolves.toContain("Проскануй");
  });
});

describe("showInExplorer", () => {
  it("says when Windows could not", async () => {
    invoke.mockResolvedValue(true);
    await expect(showInExplorer(film)).resolves.toBe(true);
    invoke.mockRejectedValue("no_scan");
    await expect(showInExplorer(film)).resolves.toBe(false);
  });
});

describe("menuPlace", () => {
  const menu = { w: 200, h: 100 };
  const screen = { w: 1000, h: 600 };

  it("opens where asked, but never past an edge", () => {
    expect(menuPlace({ x: 50, y: 60 }, menu, screen)).toEqual({ x: 50, y: 60 });
    expect(menuPlace({ x: 990, y: 590 }, menu, screen)).toEqual({ x: 792, y: 492 });
    expect(menuPlace({ x: 0, y: 0 }, menu, { w: 100, h: 50 })).toEqual({ x: 8, y: 8 });
  });
});
