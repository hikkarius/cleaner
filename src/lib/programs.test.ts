import { describe, expect, it } from "vitest";
import { startedLine, type Program } from "./programs";

const NOW = 1_800_000_000;
const program = (more: Partial<Program>): Program => ({
  title: "Гра",
  folders: [],
  name: "Game",
  bytes: 1,
  is_game: true,
  steam: null,
  started: NOW - 5 * 86_400,
  with_windows: false,
  ...more,
});

describe("startedLine", () => {
  it("is sure only of what Steam wrote down", () => {
    expect(startedLine(program({ steam: 570 }), NOW)).toBe("Востаннє грав 5 дн. тому, за даними Steam");
    expect(startedLine(program({}), NOW)).toBe("Востаннє запускав приблизно 5 дн. тому");
  });

  it("does not take silence for never", () => {
    expect(startedLine(program({ steam: 570, started: null }), NOW)).toBe("Steam не записав, коли ти грав");
    expect(startedLine(program({ started: null }), NOW)).toBe("Коли запускав, Windows не знає");
  });

  it("does not take a start with Windows for use", () => {
    expect(startedLine(program({ with_windows: true, started: null }), NOW)).toBe("Запускається разом із Windows");
    // The core gives a date here only for a start by hand.
    expect(startedLine(program({ with_windows: true }), NOW)).toBe("Востаннє запускав приблизно 5 дн. тому");
  });
});
