const UNITS = ["Б", "КБ", "МБ", "ГБ", "ТБ", "ПБ"];

/**
 * Size in Ukrainian, as Windows Explorer counts it (1 КБ = 1024 Б):
 * one decimal below 100 ("14,2 ГБ"), whole numbers above ("412 ГБ").
 */
export function formatBytes(bytes: number): string {
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  let digits = unit === 0 || value >= 100 ? 0 : 1;
  // 1023,95 КБ would round to "1024 КБ": show it as "1 МБ" instead.
  const scale = 10 ** digits;
  if (Math.round(value * scale) / scale >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
    digits = 1;
  }
  const text = new Intl.NumberFormat("uk-UA", {
    maximumFractionDigits: digits,
    useGrouping: false,
  }).format(value);
  return `${text} ${UNITS[unit]}`;
}

/** A number with the right Ukrainian form of its word: 1 файл, 3 файли, 12 файлів. */
export function count(n: number, one: string, few: string, many: string): string {
  const form = new Intl.PluralRules("uk").select(n);
  const word = form === "one" ? one : form === "few" ? few : many;
  return `${n.toLocaleString("uk-UA")} ${word}`;
}
