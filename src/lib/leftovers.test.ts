import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));

const { Leftovers } = await import("./leftovers.svelte");

afterEach(() => invoke.mockReset());

describe("Leftovers", () => {
  it("says what the clean-up freed", async () => {
    const leftovers = new Leftovers();
    invoke.mockResolvedValueOnce({ bytes: 100, old_bytes: 40, recommended: true });
    await leftovers.look();
    expect(leftovers.store?.old_bytes).toBe(40);
    invoke.mockResolvedValueOnce({ bytes: 70, old_bytes: 10, recommended: false });
    await leftovers.clean();
    expect(leftovers).toMatchObject({ freed: 30, cleaning: false, problem: "" });
  });

  it("says in words why Windows would not", async () => {
    const leftovers = new Leftovers();
    invoke.mockRejectedValueOnce("restart");
    await leftovers.look();
    expect(leftovers.problem).toContain("Перезавантаж");
    invoke.mockRejectedValueOnce(new Error("odd"));
    await leftovers.look();
    expect(leftovers.problem).toContain("не впоралась");
    expect(leftovers.looking).toBe(false);
  });
});
