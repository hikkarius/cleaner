import type { Opened } from "./opened";

/** One of several equal files, as the Rust core's `duplicates::Twin`. */
export type Twin = {
  path: string;
  folders: string[];
  name: string;
  modified: number | null;
  opened: Opened | null;
  /** The one to keep, if the person asks the program to mark the rest. */
  keep: boolean;
  /** In a personal folder: it goes only alone, after a look. */
  personal: boolean;
};

/** Files with the same contents; `bytes` is the size of each. */
export type Twins = { bytes: number; files: Twin[] };

export type Found = { spare_bytes: number; groups: Twins[]; hidden_groups: number };

/** Every copy but the one worth keeping in each group, and but the personal ones. */
export function spareCopies(groups: Twins[]): Set<string> {
  return new Set(groups.flatMap((g) => g.files.filter((f) => !f.keep && !f.personal).map((f) => f.path)));
}

/** `chosen` with the spare copies of the group marked, or with none of the group. */
export function markCopies(group: Twins, chosen: Set<string>, on: boolean): Set<string> {
  const own = new Set(group.files.map((f) => f.path));
  const others = [...chosen].filter((path) => !own.has(path));
  return new Set([...others, ...(on ? spareCopies([group]) : [])]);
}

/** How much of the group is marked: "all" is every spare copy. */
export function markedCopies(group: Twins, chosen: Set<string>): "all" | "some" | "none" {
  if (!group.files.some((f) => chosen.has(f.path))) return "none";
  const spare = [...spareCopies([group])];
  return spare.length > 0 && spare.every((path) => chosen.has(path)) ? "all" : "some";
}

/** Whether `file` is the only one of its group not chosen: it must stay. */
export function isLast(group: Twins, file: Twin, chosen: Set<string>): boolean {
  return !chosen.has(file.path) && group.files.every((f) => f === file || chosen.has(f.path));
}

/** What is chosen: the files with their size, and the sum. */
export function chosenCopies(groups: Twins[], chosen: Set<string>): { bytes: number; files: { path: string; bytes: number }[] } {
  const files = groups.flatMap((g) =>
    g.files.filter((f) => chosen.has(f.path)).map((f) => ({ path: f.path, bytes: g.bytes })),
  );
  return { bytes: files.reduce((sum, f) => sum + f.bytes, 0), files };
}

/** What is left of `found` after `gone` files went; a file left alone is no longer a copy. */
export function without(found: Found, gone: string[]): Found {
  const out = new Set(gone);
  let freed = 0;
  const groups = found.groups.flatMap((g) => {
    const files = g.files.filter((f) => !out.has(f.path));
    freed += g.bytes * (g.files.length - 1 - Math.max(0, files.length - 1));
    return files.length > 1 ? [{ ...g, files }] : [];
  });
  return { ...found, groups, spare_bytes: found.spare_bytes - freed };
}
