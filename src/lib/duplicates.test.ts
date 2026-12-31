import { describe, expect, it } from "vitest";
import { chosenCopies, isLast, markCopies, markedCopies, spareCopies, without, type Found, type Twin } from "./duplicates";

const file = (path: string, keep = false): Twin => ({ path, folders: [], name: path, modified: null, opened: null, keep, personal: false });
const film = { bytes: 10, files: [file("a", true), file("b"), file("c")] };
const photo = { bytes: 3, files: [file("x"), file("y", true)] };
const found: Found = { spare_bytes: 30, groups: [film, photo], hidden_groups: 4 };

describe("equal files", () => {
  it("marks every copy but the one to keep", () => {
    expect([...spareCopies(found.groups)]).toEqual(["b", "c", "x"]);
  });

  it("never marks a personal file by itself", () => {
    const own = { ...film, files: [film.files[0], { ...film.files[1], personal: true }, film.files[2]] };
    expect([...spareCopies([own])]).toEqual(["c"]);
  });

  it("marks a whole group, and tells how much of it is marked", () => {
    const chosen = markCopies(film, new Set(["a", "x"]), true);
    expect([...chosen].sort()).toEqual(["b", "c", "x"]);
    expect(markedCopies(film, chosen)).toBe("all");
    expect(markedCopies(film, new Set(["b"]))).toBe("some");
    expect(markedCopies(film, new Set(["a"]))).toBe("some");
    expect([...markCopies(film, chosen, false)]).toEqual(["x"]);
    expect(markedCopies(film, new Set(["x"]))).toBe("none");
  });

  it("does not let the last one be chosen", () => {
    expect(isLast(film, film.files[0], new Set(["b"]))).toBe(false);
    expect(isLast(film, film.files[0], new Set(["b", "c"]))).toBe(true);
    expect(isLast(film, film.files[1], new Set(["b", "c"]))).toBe(false);
  });

  it("adds up what is chosen", () => {
    expect(chosenCopies(found.groups, new Set(["b", "x", "gone"]))).toEqual({
      bytes: 13,
      files: [
        { path: "b", bytes: 10 },
        { path: "x", bytes: 3 },
      ],
    });
  });

  it("drops what went, and groups with nothing left to compare", () => {
    const after = without(found, ["b", "x"]);
    expect(after.groups.map((g) => g.files.map((f) => f.path))).toEqual([["a", "c"]]);
    expect(after).toMatchObject({ spare_bytes: 17, hidden_groups: 4 });
    // Even the last two at once count only what was spare.
    expect(without(found, ["x", "y"]).spare_bytes).toBe(27);
  });
});
