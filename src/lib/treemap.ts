export type Rect = { x: number; y: number; w: number; h: number };
export type Tile<T> = Rect & { item: T };

/**
 * Squarified treemap (Bruls, Huizing, van Wijk 2000): splits `rect` into one tile per item,
 * each tile's area proportional to its value, tiles kept as close to squares as the order allows.
 * Items are laid out biggest first; items of value 0 or less get no tile.
 */
export function squarify<T>(items: { value: number; item: T }[], rect: Rect): Tile<T>[] {
  const kept = items.filter((i) => i.value > 0).sort((a, b) => b.value - a.value);
  const total = kept.reduce((sum, i) => sum + i.value, 0);
  if (kept.length === 0 || rect.w <= 0 || rect.h <= 0) return [];

  const scale = (rect.w * rect.h) / total;
  const areas = kept.map((i) => i.value * scale);
  const tiles: Tile<T>[] = [];
  let free = { ...rect };
  let start = 0;

  while (start < areas.length) {
    const side = Math.min(free.w, free.h);
    let end = start + 1;
    while (end < areas.length && worst(areas, start, end + 1, side) <= worst(areas, start, end, side)) {
      end += 1;
    }
    const rowArea = sum(areas, start, end);
    if (free.w >= free.h) {
      // A column along the left edge.
      const width = rowArea / free.h;
      let y = free.y;
      for (let i = start; i < end; i++) {
        const height = areas[i] / width;
        tiles.push({ x: free.x, y, w: width, h: height, item: kept[i].item });
        y += height;
      }
      free = { x: free.x + width, y: free.y, w: free.w - width, h: free.h };
    } else {
      // A row along the top edge.
      const height = rowArea / free.w;
      let x = free.x;
      for (let i = start; i < end; i++) {
        const width = areas[i] / height;
        tiles.push({ x, y: free.y, w: width, h: height, item: kept[i].item });
        x += width;
      }
      free = { x: free.x, y: free.y + height, w: free.w, h: free.h - height };
    }
    start = end;
  }
  return tiles;
}

function sum(areas: number[], start: number, end: number): number {
  let total = 0;
  for (let i = start; i < end; i++) total += areas[i];
  return total;
}

/** The worst aspect ratio in a row of areas laid along a side of this length (lower is better). */
function worst(areas: number[], start: number, end: number, side: number): number {
  const total = sum(areas, start, end);
  let max = 0;
  let min = Infinity;
  for (let i = start; i < end; i++) {
    max = Math.max(max, areas[i]);
    min = Math.min(min, areas[i]);
  }
  const s2 = side * side;
  return Math.max((s2 * max) / (total * total), (total * total) / (s2 * min));
}
