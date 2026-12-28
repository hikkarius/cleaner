import { describe, expect, it } from "vitest";
import { KINDS, REST, SAFETY_LABELS } from "./classes";

describe("KINDS", () => {
  it("gives every kind its own colour and a word", () => {
    const colours = [...Object.values(KINDS).map((k) => k.colour), REST.colour];
    expect(new Set(colours).size).toBe(colours.length);
    for (const kind of Object.values(KINDS)) expect(kind.label.length).toBeGreaterThan(0);
  });
});

describe("SAFETY_LABELS", () => {
  it("names the four marks of the plan", () => {
    expect(Object.values(SAFETY_LABELS)).toEqual(["Можна прибрати", "Подивись сам", "Не чіпати", "Невідомо"]);
  });
});
