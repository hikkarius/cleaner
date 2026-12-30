import { describe, expect, it } from "vitest";
import { NAMES, SECTIONS, SETTINGS, sectionOf, type View } from "./views";

describe("the menu", () => {
  it("leads to every screen once", () => {
    const led = [...SECTIONS, SETTINGS].flatMap(({ views }) => views);
    expect(led.toSorted()).toEqual(Object.keys(NAMES).toSorted());
  });

  it("knows the line a screen is under", () => {
    expect(sectionOf("programs").title).toBe("Що займає місце");
    expect(sectionOf("twins").title).toBe("Прибирання");
    expect(sectionOf("settings" satisfies View)).toBe(SETTINGS);
  });
});
