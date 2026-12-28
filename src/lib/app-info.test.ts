import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { loadAppInfo } = await import("./app-info");

afterEach(() => invoke.mockReset());

describe("loadAppInfo", () => {
  it("returns what the Rust core sends", async () => {
    invoke.mockResolvedValue({ name: "Чистильник", version: "0.1.0" });
    await expect(loadAppInfo()).resolves.toEqual({ name: "Чистильник", version: "0.1.0" });
    expect(invoke).toHaveBeenCalledWith("app_info");
  });

  it("returns null outside the Tauri window", async () => {
    invoke.mockRejectedValue(new Error("no Tauri"));
    await expect(loadAppInfo()).resolves.toBeNull();
  });
});
