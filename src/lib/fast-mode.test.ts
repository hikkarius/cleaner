import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { loadFastMode, restartAsAdmin } = await import("./fast-mode");

afterEach(() => invoke.mockReset());

describe("loadFastMode", () => {
  it("says what the core says", async () => {
    invoke.mockResolvedValue(true);
    await expect(loadFastMode()).resolves.toBe(true);
    expect(invoke).toHaveBeenCalledWith("fast_mode");
  });

  it("is null outside the Tauri window", async () => {
    invoke.mockRejectedValue(new Error("no Tauri"));
    await expect(loadFastMode()).resolves.toBeNull();
  });
});

describe("restartAsAdmin", () => {
  it("has nothing to say when the new copy starts", async () => {
    invoke.mockResolvedValue(undefined);
    await expect(restartAsAdmin()).resolves.toBeNull();
    expect(invoke).toHaveBeenCalledWith("restart_as_admin");
  });

  it("explains a no in Windows' question", async () => {
    invoke.mockRejectedValue("declined");
    await expect(restartAsAdmin()).resolves.toMatch(/не дала прав/);
  });

  it("explains any other failure", async () => {
    invoke.mockRejectedValue(new Error("no Tauri"));
    await expect(restartAsAdmin()).resolves.toMatch(/Не вдалося/);
  });
});
