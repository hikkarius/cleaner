import { describe, expect, it } from "vitest";
import { isOfDrive, SCREENS } from "./views";

describe("the screens", () => {
  it("each say what they are for in one short line", () => {
    for (const [view, { about }] of Object.entries(SCREENS)) {
      if (view === "settings") continue; // its rows explain themselves
      expect(about, view).toMatch(/\.$/);
      expect(about.length, view).toBeLessThanOrEqual(100);
    }
  });

  it("show the drive, except the history and the settings", () => {
    expect(isOfDrive("clean")).toBe(true);
    expect(isOfDrive("history")).toBe(false);
    expect(isOfDrive("settings")).toBe(false);
  });
});
