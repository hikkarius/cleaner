import { describe, expect, it } from "vitest";
import { squarify, type Tile } from "./treemap";

const rect = { x: 10, y: 20, w: 600, h: 400 };
const area = (t: { w: number; h: number }) => t.w * t.h;
const close = (a: number, b: number) => Math.abs(a - b) < 1e-6;

function overlaps(a: Tile<unknown>, b: Tile<unknown>): boolean {
  const eps = 1e-6;
  return a.x < b.x + b.w - eps && b.x < a.x + a.w - eps && a.y < b.y + b.h - eps && b.y < a.y + a.h - eps;
}

describe("squarify", () => {
  const items = [6, 6, 4, 3, 2, 2, 1].map((value, i) => ({ value, item: `n${i}` }));
  const tiles = squarify(items, rect);

  it("gives every item a tile, biggest first", () => {
    expect(tiles.map((t) => t.item)).toEqual(["n0", "n1", "n2", "n3", "n4", "n5", "n6"]);
  });

  it("fills the whole rectangle in proportion to the values", () => {
    const total = tiles.reduce((s, t) => s + area(t), 0);
    expect(close(total, area(rect))).toBe(true);
    expect(close(area(tiles[0]) / area(tiles[6]), 6)).toBe(true);
  });

  it("keeps tiles inside the rectangle and apart from each other", () => {
    for (const t of tiles) {
      expect(t.x).toBeGreaterThanOrEqual(rect.x - 1e-6);
      expect(t.y).toBeGreaterThanOrEqual(rect.y - 1e-6);
      expect(t.x + t.w).toBeLessThanOrEqual(rect.x + rect.w + 1e-6);
      expect(t.y + t.h).toBeLessThanOrEqual(rect.y + rect.h + 1e-6);
    }
    for (let i = 0; i < tiles.length; i++) {
      for (let j = i + 1; j < tiles.length; j++) {
        expect(overlaps(tiles[i], tiles[j])).toBe(false);
      }
    }
  });

  it("keeps tiles close to squares for even values", () => {
    const even = squarify([1, 1, 1, 1].map((value) => ({ value, item: value })), { x: 0, y: 0, w: 100, h: 100 });
    for (const t of even) expect(close(t.w, 50) && close(t.h, 50)).toBe(true);
  });

  it("drops items of zero size and handles empty input", () => {
    expect(squarify([{ value: 0, item: "z" }, { value: 5, item: "a" }], rect).map((t) => t.item)).toEqual(["a"]);
    expect(squarify([], rect)).toEqual([]);
    expect(squarify([{ value: 1, item: "a" }], { x: 0, y: 0, w: 0, h: 10 })).toEqual([]);
  });
});
