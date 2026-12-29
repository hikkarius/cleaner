import { expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { basisLine, loadOld, touchedLine, type Old } from "./stale";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const DAY = 86_400;
const NOW = 1_800_000_000;
const film: Old = {
  folders: ["Films"],
  name: "a.mkv",
  is_folder: false,
  bytes: 5,
  in_cloud: 0,
  file_count: 1,
  modified: NOW - 700 * DAY,
  opened: { at: NOW - 400 * DAY, source: "access" },
  what: "Відео.",
  personal: null,
  refusal: null,
};

test("a line says both dates, and never a later opening as an old one", () => {
  expect(touchedLine(film, 365, NOW)).toMatch(/^відкривали приблизно 1 р. тому .*змінено/);
  const copied: Old = { ...film, opened: { at: NOW - 199 * DAY, source: "access" } };
  expect(touchedLine(copied, 365, NOW)).toMatch(/^змінено .* у цьому Windows не відкривали$/);
  expect(touchedLine({ ...film, opened: null }, 365, NOW)).not.toContain("відкривали");
});

test("the basis is said when Windows knows too little", () => {
  expect(basisLine(null, 365, NOW)).toContain("не записує");
  expect(basisLine(NOW - 200 * DAY, 365, NOW)).toContain("лише з");
  expect(basisLine(NOW - 200 * DAY, 182, NOW)).toContain("приблизна");
});

test("a failed look is told apart from an empty one", async () => {
  vi.mocked(invoke).mockRejectedValueOnce("no_scan");
  expect(await loadOld(365)).toBeNull();
});
