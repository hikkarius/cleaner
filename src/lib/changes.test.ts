import { expect, it } from "vitest";
import { newsLine, signed } from "./changes";

const GB = 1024 ** 3;
const news = (by: number) => {
  const { before, amount, after } = newsLine({ since: Date.UTC(2026, 11, 22, 12) / 1000, by, folders: [] });
  return [before, amount, after].filter(Boolean).join(" ");
};

it("says how much more or less is taken, and since when", () => {
  expect(news(11.4 * GB)).toBe("З 22 грудня стало на 11,4 ГБ більше");
  expect(news(-2 * GB)).toBe("З 22 грудня стало на 2 ГБ менше");
  expect(news(1024)).toBe("З 22 грудня разом майже без змін, але всередині так:");
});

it("shows which way a folder went", () => {
  expect(signed(8.2 * GB)).toBe("+8,2 ГБ");
  expect(signed(-GB)).toBe("−1 ГБ");
});
