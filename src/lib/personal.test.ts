import { beforeEach, expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { addPersonal, chooseFolder, countsLine, folderTitle, placeLine, themeOf, type PersonalFolder } from "./personal";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
beforeEach(() => vi.mocked(invoke).mockReset());

const none = { documents: 0, tables: 0, slides: 0, photos: 0, videos: 0 };

test("counts name only what there is, in the right form", () => {
  expect(countsLine({ ...none, documents: 21, tables: 2, slides: 5 })).toBe("21 документ · 2 таблиці · 5 презентацій");
  expect(countsLine(none)).toBe("");
});

test("a place is said in the words of Explorer", () => {
  expect(placeLine("C:\\", ["Users", "a", "OneDrive", "Рабочий стол"])).toBe("OneDrive › Робочий стіл");
  expect(placeLine("C:\\", ["Users", "a", "Documents", "Old"])).toBe("Документи › Old");
  expect(placeLine("D:\\", [])).toBe("Диск D:");
});

test("loose files are called by their place", () => {
  const folder: PersonalFolder = {
    folders: ["Users", "a"],
    name: "Desktop",
    bytes: 1,
    in_cloud: 0,
    counts: none,
    loose: true,
    opened: null,
    refusal: "main_folder",
  };
  expect(folderTitle(folder)).toBe("Файли просто тут: Робочий стіл");
  expect(folderTitle({ ...folder, loose: false })).toBe("Desktop");
});

test("a folder that can't be added says why", async () => {
  vi.mocked(invoke).mockRejectedValueOnce("not_yours");
  expect(await addPersonal(["Windows"])).toHaveProperty("why");
  vi.mocked(invoke).mockResolvedValueOnce("study");
  expect(await addPersonal(["Диплом"])).toEqual({ theme: "study" });
  vi.mocked(invoke).mockRejectedValueOnce("elsewhere");
  expect(await chooseFolder()).toHaveProperty("why");
  vi.mocked(invoke).mockRejectedValueOnce("failed");
  expect(await themeOf({ folders: [], name: "x" })).toBeNull();
});
