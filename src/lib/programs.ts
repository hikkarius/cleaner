import { invoke } from "@tauri-apps/api/core";
import { formatAgo } from "./opened";

/** One game or program on the scanned drive, as the Rust core's `programs::Program`. */
export type Program = {
  title: string;
  folders: string[];
  name: string;
  bytes: number;
  is_game: boolean;
  /** Its number in Steam, for games from there. */
  steam: number | null;
  /** When it was last started, seconds since 1970; null when nothing tells. */
  started: number | null;
  /** It starts by itself with Windows; `started` is then only a start by hand. */
  with_windows: boolean;
};

export type Programs = {
  list: Program[];
  /** Bigger programs that do not say where they lie, so they are not in the list. */
  unplaced: number;
};

/** The games and programs on the scanned drive; null if they could not be found out. */
export async function loadPrograms(): Promise<Programs | null> {
  try {
    return await invoke<Programs>("installed_programs");
  } catch {
    return null;
  }
}

/** Opens the game's page in Steam, or Windows' list of programs; false if it could not. */
export async function openRemover(steam: number | null): Promise<boolean> {
  try {
    return await invoke<boolean>("open_remover", { steam });
  } catch {
    return false;
  }
}

/** When it was last started, as surely as that is known. `now` is in seconds since 1970. */
export function startedLine(program: Program, now: number): string {
  const { started, steam, with_windows } = program;
  if (steam !== null) return started === null ? "Steam не записав, коли ти грав" : `Востаннє грав ${formatAgo(started, now)}, за даними Steam`;
  if (started !== null) return `Востаннє запускав приблизно ${formatAgo(started, now)}`;
  return with_windows ? "Запускається разом із Windows" : "Коли запускав, Windows не знає";
}
