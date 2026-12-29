import type { CategoryTotal } from "./categories";
import type { Drive } from "./drives";
import type { CleanupGroup } from "./cleanup";

/** The drive to show first: C:, else the first built-in one, else whatever there is. */
export function firstDrive(drives: Drive[]): Drive | undefined {
  return (
    drives.find((d) => d.root.toUpperCase().startsWith("C:")) ?? drives.find((d) => d.kind === "fixed") ?? drives[0]
  );
}

/** How much of the drive is taken but was not seen by the scan. */
export function unseenBytes(drive: Drive, categories: CategoryTotal[]): number {
  return Math.max(0, drive.used_bytes - seenBytes(categories));
}

/**
 * The parts of the drive's bar in percent. Files with several names (hard links) can add up to more
 * than is taken; then the parts share the taken space instead of running over the free space.
 */
export function barShares(
  drive: Drive,
  categories: CategoryTotal[],
): { groups: number[]; unseen: number } {
  if (drive.total_bytes <= 0) return { groups: categories.map(() => 0), unseen: 0 };
  const seen = seenBytes(categories);
  const squeeze = seen > drive.used_bytes ? drive.used_bytes / seen : 1;
  const percent = (bytes: number) => (bytes / drive.total_bytes) * 100;
  return {
    groups: categories.map((c) => percent(c.bytes * squeeze)),
    unseen: percent(unseenBytes(drive, categories)),
  };
}

/** What can go without a second thought, and what the person must look through first. */
export function cleanable(groups: CleanupGroup[]): { safe: number; review: number } {
  const sum = (safe: boolean) =>
    groups.filter((g) => g.on_by_default === safe).reduce((bytes, g) => bytes + g.bytes, 0);
  return { safe: sum(true), review: sum(false) };
}

function seenBytes(categories: CategoryTotal[]): number {
  return categories.reduce((sum, c) => sum + c.bytes, 0);
}
