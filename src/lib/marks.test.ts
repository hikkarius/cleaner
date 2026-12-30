import { beforeEach, describe, expect, it, vi } from "vitest";
import { Marks, recycleMarked, whyNotMarked, type Marked } from "./marks.svelte";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const file = (path: string, bytes = 1): Marked => {
  const parts = path.split("\\");
  return { folders: parts.slice(0, -1), name: parts.at(-1) ?? "", is_folder: false, bytes };
};

describe("marks", () => {
  it("adds up what is marked, each thing once", () => {
    const marks = new Marks();
    marks.set(file("Films\\a.mkv", 5), true);
    marks.set(file("Films\\a.mkv", 5), true);
    marks.set(file("Films\\b.mkv", 2), true);
    expect(marks.bytes).toBe(7);
    marks.set(file("Films\\a.mkv", 5), false);
    expect(marks.has(file("Films\\a.mkv"))).toBe(false);
    expect(marks.has(file("Films\\b.mkv"))).toBe(true);
  });

  it("forgets what went, and all that was in it", () => {
    const marks = new Marks();
    for (const path of ["Films\\a.mkv", "Films 2\\b.mkv", "c.zip"]) marks.set(file(path), true);
    marks.drop(["Films", "c.zip"]);
    expect(marks.things.map((t) => t.name)).toEqual(["b.mkv"]);
  });

  it("marks a row of things with Shift, and all of them, but never what must stay", () => {
    const marks = new Marks();
    const free = (path: string) => ({ ...file(path), refusal: null, personal: null });
    const game = { ...file("c"), refusal: "game" as const, personal: null };
    const list = [free("a"), free("b"), game, free("d"), free("e")];
    const names = () => marks.things.map((t) => t.name);
    marks.press(list[3], list, true); // nothing was pressed before
    expect(names()).toEqual(["d"]);
    marks.press(list[1], list, true);
    expect(names()).toEqual(["b", "d"]);
    marks.press(list[1], list, false);
    expect(names()).toEqual(["d"]);
    marks.all(list);
    expect(names().sort()).toEqual(["a", "b", "d", "e"]);
  });

  it("keeps no marks once the marking ends", () => {
    const marks = new Marks();
    marks.turn(true);
    marks.set(file("c.zip"), true);
    marks.turn(false);
    expect([marks.on, marks.things]).toEqual([false, []]);
  });

  it("says why a thing can't be marked", () => {
    expect(whyNotMarked({ refusal: null, personal: null })).toBe("");
    expect(whyNotMarked({ refusal: "game", personal: false })).toContain("Гру");
    expect(whyNotMarked({ refusal: null, personal: "study" })).toContain("особисте");
  });
});

describe("recycleMarked", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("tells what went from what stayed and what was not reached", async () => {
    const left = [{ path: "C:\\Films\\b.mkv", group: null, bytes: 1, why: "busy" }];
    invoke.mockResolvedValue({ outcome: { recycled: 1, recycled_bytes: 1, at: 7, left, not_reached: 1 }, remaining: {} });
    const things = ["Films\\a.mkv", "Films\\b.mkv", "c.zip"].map((path) => file(path));
    expect((await recycleMarked("C:\\", things))?.gone).toEqual(["Films\\a.mkv"]);
    expect(invoke).toHaveBeenCalledWith("recycle_marked", {
      things: [
        { folders: ["Films"], name: "a.mkv" },
        { folders: ["Films"], name: "b.mkv" },
        { folders: [], name: "c.zip" },
      ],
    });
  });

  it("is null when it could not run", async () => {
    invoke.mockRejectedValue("no_scan");
    expect(await recycleMarked("C:\\", [file("c.zip")])).toBeNull();
  });
});
