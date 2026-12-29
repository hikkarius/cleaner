import { describe, expect, it } from "vitest";
import { SAFETY_LABELS } from "./classes";

describe("SAFETY_LABELS", () => {
  it("names the four marks of the plan", () => {
    expect(Object.values(SAFETY_LABELS)).toEqual(["Можна прибрати", "Подивись сам", "Не чіпати", "Невідомо"]);
  });
});
