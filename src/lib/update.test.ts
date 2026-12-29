import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { findUpdate, installUpdate, rememberTry, triedBefore } = await import("./update");

beforeEach(() => {
  const store: Record<string, string> = {};
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => store[key] ?? null,
    setItem: (key: string, value: string) => (store[key] = value),
  });
});

afterEach(() => {
  invoke.mockReset();
  vi.unstubAllGlobals();
});

describe("update", () => {
  it("says which version is newer, and nothing when it cannot tell", async () => {
    invoke.mockResolvedValue("0.5.7");
    await expect(findUpdate()).resolves.toBe("0.5.7");
    invoke.mockRejectedValue(new Error("no Tauri"));
    await expect(findUpdate()).resolves.toBeNull();
  });

  it("comes back quietly when the install fails", async () => {
    invoke.mockRejectedValue("failed");
    await expect(installUpdate()).resolves.toBeUndefined();
    expect(invoke).toHaveBeenCalledWith("install_update");
  });

  it("tries each version by itself only once", () => {
    expect(triedBefore("0.5.7")).toBe(false);
    rememberTry("0.5.7");
    expect(triedBefore("0.5.7")).toBe(true);
    expect(triedBefore("0.5.8")).toBe(false);
  });

  it("never tries by itself when it cannot remember", () => {
    vi.stubGlobal("localStorage", undefined);
    rememberTry("0.5.7");
    expect(triedBefore("0.5.7")).toBe(true);
  });
});
