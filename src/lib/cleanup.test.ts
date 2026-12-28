import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const {
  chosenItems,
  chosenTotal,
  groupState,
  initialSelection,
  loadCleanup,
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

describe("talking to the core", () => {
  it("asks for the plan and sends the chosen ids", async () => {
    const offer = { generation: 3, groups: [temp] };
    invoke
      .mockResolvedValueOnce(offer)
      .mockResolvedValueOnce({ recycled: 2, recycled_bytes: 150, skipped: 0 });
    await expect(loadCleanup()).resolves.toEqual(offer);
    expect(invoke).toHaveBeenCalledWith("cleanup_plan");
    await expect(recycleItems(3, [0, 1])).resolves.toEqual({
      recycled: 2,
      recycled_bytes: 150,
      skipped: 0,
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
