import { invoke } from "@tauri-apps/api/core";

type DriveKind = "fixed" | "removable" | "network" | "optical" | "ram_disk" | "unknown";

export type Drive = {
  root: string;
  label: string;
  kind: DriveKind;
  file_system: string;
  total_bytes: number;
  free_bytes: number;
  used_bytes: number;
};

const KIND_NAMES: Record<DriveKind, string> = {
  fixed: "Локальний диск",
  removable: "Знімний диск",
  network: "Мережевий диск",
  optical: "Оптичний диск",
  ram_disk: "RAM-диск",
  unknown: "Диск",
};

/** Asks the Rust core for all drives; an empty list outside the Tauri window. */
export async function loadDrives(): Promise<Drive[]> {
  try {
    return await invoke<Drive[]>("list_drives");
  } catch {
    return [];
  }
}

/** "C:" from "C:\". */
export function driveLetter(drive: Drive): string {
  return drive.root.replace(/\\+$/, "");
}

/** The volume's own name, or what kind of drive it is when it has none. */
export function driveName(drive: Drive): string {
  return drive.label.trim() || KIND_NAMES[drive.kind];
}

/** How full the drive is, 0–100, rounded. An empty drive of size 0 counts as 0. */
export function usedPercent(drive: Drive): number {
  if (drive.total_bytes <= 0) return 0;
  return Math.min(100, Math.round((drive.used_bytes / drive.total_bytes) * 100));
}
