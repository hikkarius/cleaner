import { test as base, expect, type Page } from "@playwright/test";

const GB = 1024 ** 3;
const DAY = 86_400;
/** 29 December 2026; the page's own clock is set to it. */
export const NOW = 1_798_531_200;

const kind = (kind: string, safety: string, what: string) => ({ kind, safety, what });
const VIDEO = kind("video", "review", "Відео.");
const SYSTEM = kind("system", "keep", "Частина Windows.");
const ARCHIVE = kind("archives", "review", "Архів.");

const entry = (name: string, gb: number, is_folder: boolean, cls: object, refusal: string | null = null) => ({
  name,
  bytes: gb * GB,
  is_folder,
  file_count: is_folder ? 1234 : 0,
  modified: NOW - 100 * DAY,
  unreadable: false,
  class: cls,
  opened: null,
  in_cloud: 0,
  refusal,
});

const twin = (path: string, keep: boolean) => ({
  path,
  folders: path.split("\\").slice(1, -1),
  name: path.split("\\").at(-1),
  modified: NOW - 50 * DAY,
  opened: null,
  keep,
  personal: false,
});

const personal = (folders: string[], name: string, gb: number, refusal: string | null = null) => ({
  folders,
  name,
  bytes: gb * GB,
  in_cloud: 0,
  counts: { documents: 127, tables: 9, slides: 23, photos: 0, videos: 0 },
  loose: false,
  opened: { at: NOW - 3 * DAY, source: "recent" },
  refusal,
});

const old = (folders: string[], name: string, gb: number, is_folder: boolean, refusal: string | null = null) => ({
  folders,
  name,
  is_folder,
  bytes: gb * GB,
  in_cloud: 0,
  file_count: is_folder ? 1068 : 1,
  modified: NOW - 700 * DAY,
  opened: { at: NOW - 199 * DAY, source: "access" },
  what: "Відео.",
  personal: null,
  refusal,
});

const program = (title: string, gb: number, more: object = {}) => ({
  title,
  folders: ["Program Files"],
  name: title,
  bytes: gb * GB,
  is_game: false,
  steam: null,
  started: NOW - 5 * DAY,
  with_windows: false,
  ...more,
});

const big = (folders: string[], name: string, gb: number, more: object = {}) => ({
  folders,
  name,
  bytes: gb * GB,
  modified: NOW - 100 * DAY,
  class: VIDEO,
  opened: null,
  refusal: null,
  personal: false,
  ...more,
});

export const FILM = String.raw`C:\Users\a\Videos\Стрім.mp4`;
export const SPARE = String.raw`C:\Users\a\Downloads\Стрім (1).mp4`;

const item = (id: number, group: string, path: string, gb: number) => ({
  id,
  group,
  path,
  is_folder: true,
  bytes: gb * GB,
  newest: NOW - 30 * DAY,
});

const categories = [
  ["games", 128],
  ["video", 96],
  ["windows", 46],
  ["archives", 12],
].map(([category, gb]) => ({ category, bytes: Number(gb) * GB, files: 1000 }));

/** What the Rust side answers to each command. */
export const ANSWERS: Record<string, unknown> = {
  app_info: { name: "Чистильник", version: "1.0.0" },
  fast_mode: false,
  open_kept_scan: null,
  asked_to_scan: null,
  list_drives: [
    {
      root: "C:\\",
      label: "",
      kind: "fixed",
      file_system: "NTFS",
      total_bytes: 476 * GB,
      free_bytes: 31 * GB,
      used_bytes: 445 * GB,
    },
  ],
  start_scan: {
    root: "C:\\",
    bytes: 432 * GB,
    in_cloud: 0,
    file_count: 812_345,
    folder_count: 140_221,
    skipped: 12,
    elapsed_ms: 4000,
    method: "walk",
    categories,
  },
  folder_entries: {
    bytes: 432 * GB,
    hidden_count: 0,
    hidden_bytes: 0,
    entries: [
      entry("Backup", 20, true, ARCHIVE),
      entry("Windows", 46, true, SYSTEM, "protected"),
      entry("Дуже довга назва папки, яка не вміщається в один рядок і має бути обрізана без зламаного вигляду", 9, true, ARCHIVE),
    ],
  },
  biggest_files: {
    untouchable: [
      big(["Games"], "pak01_dir.vpk", 2, { refusal: "game", class: kind("games", "keep", "Гра.") }),
      big([], "pagefile.sys", 8, { refusal: "protected", class: SYSTEM }),
    ],
    files: [
    {
      folders: ["Users", "a", "Videos"],
      name: "Стрім.mp4",
      bytes: 9 * GB,
      modified: NOW - 100 * DAY,
      class: VIDEO,
      opened: null,
      refusal: null,
      personal: false,
    },
    big(["Users", "a", "Downloads"], "Запис екрана.mkv", 4),
    big(["Users", "a", "Desktop", "Уроки"], "Урок 1.mp4", 3, { personal: true }),
  ]},
  cleanup_plan: {
    generation: 1,
    elsewhere: [{ title: "Spotify", how: "Прибирай у Spotify: Налаштування → Сховище → Очистити кеш.", bytes: 3 * GB }],
    groups: [
      {
        group: "temp",
        title: "Тимчасові файли",
        what: "Їх лишають програми під час роботи.",
        on_by_default: true,
        bytes: 9 * GB,
        ids: [0],
        items: [item(0, "temp", String.raw`C:\Users\a\AppData\Local\Temp\x`, 9)],
      },
      {
        group: "installers",
        title: "Старі інсталятори",
        what: "Познач сам, що вже не потрібно.",
        on_by_default: false,
        bytes: 2 * GB,
        ids: [1],
        items: [item(1, "installers", String.raw`C:\Users\a\Downloads\setup.exe`, 2)],
      },
    ],
  },
  personal_folders: [
    {
      theme: "study",
      bytes: 6 * GB,
      in_cloud: 0,
      counts: { documents: 254, tables: 18, slides: 46, photos: 0, videos: 0 },
      folders: [
        personal(["Users", "a", "OneDrive", "Рабочий стол"], "Університет", 5, "cloud"),
        personal(["Users", "a", "Documents"], "Курсова", 1),
      ],
    },
    {
      theme: "documents",
      bytes: GB,
      in_cloud: 0,
      counts: { documents: 12, tables: 1, slides: 0, photos: 0, videos: 0 },
      folders: [{ ...personal(["Users", "a"], "Documents", 1, "main_folder"), loose: true }],
    },
  ],
  old_things: {
    known_since: NOW - 200 * DAY,
    hidden_count: 3,
    things: [
      old(["Users", "a", "OneDrive", "Рабочий стол"], "Стара система", 6, true, "cloud"),
      { ...old(["Users", "a", "Videos"], "Весілля 2023.mp4", 4, false), personal: "media" },
      old(["Films"], "film.mkv", 2, false),
    ],
  },
  installed_programs: {
    unplaced: 2,
    list: [
      program("Dota 2", 77.4, { folders: ["Program Files (x86)", "Steam", "steamapps", "common"], name: "dota 2 beta", is_game: true, steam: 570 }),
      program("The Witcher", 15.7, { is_game: true, steam: 20900, started: NOW - 800 * DAY }),
      program("Гра без Steam", 3.3, { is_game: true, started: null }),
      program("Відеоредактор", 4.2, { started: NOW - 95 * DAY }),
      program("Месенджер", 0.6, { with_windows: true, started: null }),
      program("Калькулятор", 0.01),
    ],
  },
  open_remover: true,
  what_changed: {
    since: NOW - 7 * DAY,
    by: 11.4 * GB,
    folders: [
      { folders: ["Users", "a", "Videos"], by: 8.2 * GB, bytes: 96 * GB, gone: false },
      { folders: ["Users", "a", "Downloads"], by: 3.1 * GB, bytes: 14 * GB, gone: false },
      { folders: ["Backup"], by: -2 * GB, bytes: 0, gone: true },
      { folders: ["Games", "Counter-Strike 2"], by: 1.4 * GB, bytes: 62 * GB, gone: false },
    ],
  },
  crowded_folders: [
    {
      folders: ["Users", "a", "Pictures"],
      name: "Іконки",
      small_files: 48_211,
      small_bytes: 0.4 * GB,
      bytes: 1.2 * GB,
      what: "Твої файли.",
      refusal: null,
    },
  ],
  personal_theme: null,
  choose_folder: ["Users", "a", "Downloads", "Уроки"],
  add_personal: "tutoring",
  open_folder: true,
  recycle_items: { recycled: 1, recycled_bytes: 9 * GB, at: NOW, not_reached: 0, left: [] },
  recycle_entry: {
    at: NOW,
    remaining: { bytes: 412 * GB, in_cloud: 0, file_count: 812_000, folder_count: 140_000, categories },
  },
  still_in_bin: [[NOW - 600, 1243]],
  put_back: { count: 2, bytes: 13 * GB, missing: 0, taken: 0, failed: 0, unnamed: 0 },
  can_open: true,
  open_file: true,
  find_duplicates: {
    spare_bytes: 9 * GB,
    hidden_groups: 0,
    groups: [{ bytes: 9 * GB, files: [twin(SPARE, false), twin(FILM, true)] }],
  },
  recycle_duplicates: {
    outcome: { recycled: 1, recycled_bytes: 9 * GB, at: NOW, not_reached: 0, left: [] },
    remaining: { bytes: 423 * GB },
  },
  recycle_marked: {
    outcome: { recycled: 2, recycled_bytes: 13 * GB, at: NOW, not_reached: 0, left: [] },
    remaining: { bytes: 419 * GB },
  },
  past_cleanups: {
    bytes: 14 * GB,
    times: 1,
    records: [
      { at: NOW - 600, count: 1243, bytes: 14 * GB, biggest: [{ path: String.raw`C:\Backup`, bytes: 8 * GB }] },
    ],
  },
  show_in_explorer: true,
  open_recycle_bin: true,
};

type Call = [command: string, args: Record<string, unknown>];

/** The calls to the Rust side so far whose command is `command`. */
export const callsOf = (page: Page, command: string) =>
  page.evaluate((c) => (window as unknown as { calls: Call[] }).calls.filter(([name]) => name === c), command);

/** Has the Rust side answer `command` with `answer` from now on. */
export const answerWith = (page: Page, command: string, answer: unknown) =>
  page.evaluate(([c, a]) => ((window as unknown as { answers: Record<string, unknown> }).answers[c as string] = a), [
    command,
    answer,
  ]);

/** How the program opens in a test: other answers of the Rust side, and what the window remembers. */
type Opened = { answers?: Record<string, unknown>; kept?: Record<string, string> };

/** A page where the program has started and scanned the disk; any error on it fails the test. */
export const test = base.extend<{ window: Page; opened: Opened }>({
  opened: [{}, { option: true }],
  window: async ({ page, opened }, use) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.clock.setFixedTime(NOW * 1000);
    await page.addInitScript((kept) => Object.entries(kept).forEach(([key, value]) => localStorage.setItem(key, value)), { look: "full", ...opened.kept });
    await page.addInitScript((answers) => {
      const calls: Call[] = [];
      let last = 0;
      Object.assign(window, {
        calls,
        answers,
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
        __TAURI_INTERNALS__: {
          metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
          transformCallback: () => ++last,
          unregisterCallback() {},
          invoke: async (command: string, args: Record<string, unknown>) => {
            calls.push([command, args]);
            const answer = answers[command] ?? null;
            if (typeof answer === "object" && answer && "error" in answer) throw answer.error;
            return answer;
          },
        },
      });
    }, { ...ANSWERS, ...opened.answers });
    await page.goto("/");
    await expect(page.getByRole("heading", { name: /Можна звільнити/ })).toBeVisible();
    await use(page);
    expect(errors).toEqual([]);
  },
});

export { expect };
