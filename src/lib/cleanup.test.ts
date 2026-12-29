import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
const listen = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

const {
  cancelCleanup,
  chosenItems,
  chosenTotal,
  closeProgramsHelps,
  groupState,
  initialSelection,
  leftByReason,
  loadCleanup,
  onCleanupProgress,
  openRecycleBin,
  recycleItems,
  setGroup,
  setItem,
} = await import("./cleanup");
type Group = Parameters<typeof groupState>[1];

afterEach(() => invoke.mockReset());

const item = (id: number, bytes: number) => ({
  id,
  group: "temp" as const,
  path: `C:\\t\\${id}`,
  is_folder: false,
  bytes,
  newest: null,
});

const temp: Group = {
  group: "temp",
  title: "Тимчасові файли",
  what: "",
  on_by_default: true,
  // Items 0 and 1 are listed; 2 and 3 (30 bytes together) are not.
  bytes: 100 + 50 + 30,
  ids: [0, 1, 2, 3],
  items: [item(0, 100), item(1, 50)],
};

const installers: Group = {
  group: "installers",
  title: "Інсталятори",
  what: "",
  on_by_default: false,
  bytes: 500,
  ids: [4],
  items: [{ ...item(4, 500), group: "installers" }],
};

describe("selection", () => {
  it("starts with the groups ticked by default", () => {
    expect([...initialSelection([temp, installers])]).toEqual([0, 1, 2, 3]);
  });

  it("counts unlisted items only with their whole group", () => {
    let chosen = initialSelection([temp, installers]);
    expect(chosenTotal(chosen, [temp, installers])).toEqual({
      bytes: 180,
      count: 4,
    });
    chosen = setItem(chosen, 0, false);
    expect(chosenTotal(chosen, [temp, installers])).toEqual({
      bytes: 80,
      count: 3,
    });
    expect(groupState(chosen, temp)).toBe("some");
    chosen = setGroup(chosen, temp, false);
    expect(groupState(chosen, temp)).toBe("none");
    chosen = setItem(chosen, 4, true);
    expect(chosenTotal(chosen, [temp, installers])).toEqual({
      bytes: 500,
      count: 1,
    });
    expect(groupState(chosen, installers)).toBe("all");
  });

  it("names what is chosen for the confirmation and counts the rest", () => {
    const all = initialSelection([temp]);
    const { shown, more } = chosenItems(all, temp, 1);
    expect(shown.map((i) => i.id)).toEqual([0]);
    expect(more).toBe(3);
    expect(chosenItems(setGroup(all, temp, false), temp, 5)).toEqual({
      shown: [],
      more: 0,
    });
  });

  it("does not change the selection it was given", () => {
    const chosen = new Set([1]);
    setGroup(chosen, temp, true);
    setItem(chosen, 2, true);
    expect([...chosen]).toEqual([1]);
  });
});

describe("what was left", () => {
  const left = (path: string, bytes: number, why: "busy" | "changed", group: "temp" | "caches" = "temp") => ({
    path,
    bytes,
    why,
    group,
  });

  it("is gathered by reason, biggest first", () => {
    const groups = leftByReason([left("a", 5, "changed"), left("b", 10, "busy"), left("c", 20, "busy")]);
    expect(groups.map((g) => [g.bytes, g.items.map((i) => i.path)])).toEqual([
      [30, ["c", "b"]],
      [5, ["a"]],
    ]);
    expect(leftByReason([])).toEqual([]);
  });

  it("advises to close the browser only for a cache in use", () => {
    expect(closeProgramsHelps([left("a", 1, "busy", "caches")])).toBe(true);
    expect(closeProgramsHelps([left("a", 1, "busy"), left("b", 1, "changed", "caches")])).toBe(false);
  });
});

describe("talking to the core", () => {
  it("follows, stops and opens the Recycle Bin", async () => {
    const seen: unknown[] = [];
    await onCleanupProgress((p) => seen.push(p));
    expect(listen.mock.calls[0][0]).toBe("cleanup-progress");
    listen.mock.calls[0][1]({ payload: { done: 1, total: 3 } });
    expect(seen).toEqual([{ done: 1, total: 3 }]);
    await cancelCleanup();
    expect(invoke).toHaveBeenLastCalledWith("cancel_cleanup");
    invoke.mockResolvedValueOnce(true).mockRejectedValueOnce(new Error("no Tauri"));
    await expect(openRecycleBin()).resolves.toBe(true);
    await expect(openRecycleBin()).resolves.toBe(false);
  });

  it("asks for the plan and sends the chosen ids", async () => {
    const offer = { generation: 3, groups: [temp], elsewhere: [] };
    invoke
      .mockResolvedValueOnce(offer)
      .mockResolvedValueOnce({ recycled: 2, recycled_bytes: 150, left: [], not_reached: 0 });
    await expect(loadCleanup()).resolves.toEqual(offer);
    expect(invoke).toHaveBeenCalledWith("cleanup_plan");
    await expect(recycleItems(3, [0, 1])).resolves.toEqual({
      recycled: 2,
      recycled_bytes: 150,
      left: [],
      not_reached: 0,
    });
    expect(invoke).toHaveBeenLastCalledWith("recycle_items", {
      generation: 3,
      ids: [0, 1],
    });
  });

  it("gives null when the core cannot answer", async () => {
    invoke.mockRejectedValue("no_plan");
    await expect(loadCleanup()).resolves.toBeNull();
    await expect(recycleItems(1, [1])).resolves.toBeNull();
  });

  it("says why there is nothing to offer", async () => {
    invoke.mockRejectedValueOnce("rescan").mockRejectedValueOnce("other_user");
    await expect(loadCleanup()).resolves.toBe("rescan");
    await expect(loadCleanup()).resolves.toBe("other_user");
  });
});
