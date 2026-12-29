import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const setTheme = vi.fn();
const getCurrentWindow = vi.fn();
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow }));

const { chooseTheme, savedTheme } = await import("./theme");

let store: Record<string, string>;
let dataset: Record<string, string>;

beforeEach(() => {
  store = {};
  dataset = {};
  setTheme.mockResolvedValue(undefined);
  getCurrentWindow.mockReturnValue({ setTheme });
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => store[key] ?? null,
    setItem: (key: string, value: string) => (store[key] = value),
  });
  vi.stubGlobal("document", { documentElement: { dataset } });
});

afterEach(() => vi.unstubAllGlobals());

describe("theme", () => {
  it("is dark until the person chooses", () => {
    expect(savedTheme()).toBe("dark");
    store.theme = "anything";
    expect(savedTheme()).toBe("dark");
  });

  it("remembers the choice and paints the page and the title bar", () => {
    chooseTheme("light");
    expect(savedTheme()).toBe("light");
    expect(dataset.theme).toBe("light");
    expect(setTheme).toHaveBeenCalledWith("light");
    chooseTheme("dark");
    expect(savedTheme()).toBe("dark");
  });

  it("still paints the page when there is no window or storage", () => {
    getCurrentWindow.mockImplementation(() => {
      throw new Error("no Tauri");
    });
    vi.stubGlobal("localStorage", undefined);
    chooseTheme("light");
    expect(dataset.theme).toBe("light");
    expect(savedTheme()).toBe("dark");
  });
});
