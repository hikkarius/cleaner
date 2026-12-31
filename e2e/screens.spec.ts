import { ANSWERS, answerWith, callsOf, NOW, expect, FILM, SPARE, test } from "./window.ts";
import type { Page } from "@playwright/test";

/** The tabs of the full version's menu, by its lines. */
const MENU: Record<string, string[]> = {
  "Огляд": [],
  "Що займає місце": ["Карта", "Великі файли", "Багато дрібних", "Ігри й програми"],
  "Прибирання": ["Можна прибрати", "Давно не відкривав", "Однакові файли"],
  "Особисте": [],
  "Історія": [],
  "Налаштування": [],
};

/** Opens a screen of the full version as the person does: the menu, then the tab. */
async function open(window: Page, name: string) {
  const line = Object.entries(MENU).find(([, tabs]) => tabs.includes(name))?.[0] ?? name;
  await window.getByRole("navigation").getByRole("button", { name: line }).click();
  if (line !== name) await window.getByRole("group", { name: "Вкладки" }).getByRole("button", { name }).click();
}

for (const theme of ["dark", "light"]) {
  // The smallest window the program allows, and a big screen.
  for (const [width, height] of [
    [960, 640],
    [2560, 1400],
  ]) {
    test(`every screen fits ${width}×${height}, ${theme}`, async ({ window }) => {
      await window.setViewportSize({ width, height });
      if (theme === "light") {
        await open(window, "Налаштування");
        await window.getByRole("button", { name: "Світла" }).click();
      }
      for (const name of Object.entries(MENU).flatMap(([line, tabs]) => (tabs.length > 0 ? tabs : [line]))) {
        await open(window, name);
        await expect(window.getByRole("heading").first()).toBeVisible();
        const over = await window.evaluate(() => document.documentElement.scrollWidth - innerWidth);
        expect(over, `${name} is wider than the window`).toBeLessThanOrEqual(0);
      }
    });
  }
}

test("nothing goes to the Recycle Bin before the person confirms", async ({ window }) => {
  await open(window, "Можна прибрати");
  await window.getByRole("button", { name: "Прибрати…" }).click();
  const dialog = window.getByRole("dialog");
  await expect(dialog).toContainText("Temp");
  await dialog.getByRole("button", { name: "Скасувати" }).click();
  expect(await callsOf(window, "recycle_items")).toEqual([]);

  await window.getByRole("button", { name: "Прибрати…" }).click();
  await dialog.getByRole("button", { name: "Перемістити в Кошик" }).click();
  await expect(window.getByText("Відкрити Кошик").first()).toBeVisible();
  const calls = await callsOf(window, "recycle_items");
  // The installer was not marked by the person, so it stays.
  expect(calls).toHaveLength(1);
  expect(calls[0][1].ids).toEqual([0]);
});

test("what is cleaned elsewhere waits apart, folded", async ({ window }) => {
  await open(window, "Можна прибрати");
  await expect(window.getByText("Прибирай у Spotify")).toBeHidden();
  await expect(window.getByRole("button", { name: "Поради Windows" })).toBeHidden();
  await window.getByRole("button", { name: /Прибирається в інших місцях.*3 ГБ/ }).click();
  await expect(window.getByText("Прибирай у Spotify")).toBeVisible();
  await expect(window.getByRole("button", { name: "Поради Windows" })).toBeVisible();
});

test("a group to clean opens its list and is unmarked as a whole", async ({ window }) => {
  await open(window, "Можна прибрати");
  const temp = window.getByRole("checkbox", { name: "Тимчасові файли" });
  await expect(temp).toBeChecked();
  await window.getByRole("button", { name: /^Тимчасові файли/ }).click();
  await window.getByRole("checkbox", { name: /Temp/ }).uncheck();
  await expect(temp).not.toBeChecked();
  await expect(window.getByRole("button", { name: "Прибрати…" })).toBeDisabled();
});

test("one copy of equal files always stays", async ({ window }) => {
  await open(window, "Однакові файли");
  await window.getByRole("button", { name: "Шукати однакові файли" }).click();
  await expect(window.getByRole("checkbox", { name: SPARE })).toHaveCount(0); // the group is folded
  await window.getByRole("button", { name: /^Стрім\.mp4 2 копії/ }).click();
  const spare = window.getByRole("checkbox", { name: SPARE });
  const film = window.getByRole("checkbox", { name: FILM });
  await expect(spare).not.toBeChecked();
  await window.getByRole("button", { name: "Позначити зайві" }).click();
  await expect(spare).toBeChecked();
  await expect(film).toBeDisabled();
  const group = window.getByRole("checkbox", { name: "Стрім.mp4", exact: true });
  await group.uncheck();
  await expect(spare).not.toBeChecked();
  await group.check();
  await expect(spare).toBeChecked();

  await window.getByRole("button", { name: "Прибрати…" }).click();
  expect(await callsOf(window, "recycle_duplicates")).toEqual([]);
  await window.getByRole("dialog").getByRole("button", { name: "Перемістити в Кошик" }).click();
  await expect(window.getByText(/У Кошику: 1 копія/)).toBeVisible();
  expect((await callsOf(window, "recycle_duplicates"))[0][1]).toEqual({ paths: [SPARE] });
});

test("a part of Windows can't be picked, and the menu says so", async ({ window }) => {
  await open(window, "Карта");
  await window.getByRole("button", { name: "Windows", exact: false }).first().click({ button: "right" });
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик…" })).toBeDisabled();
  await expect(window.getByRole("menuitem", { name: "Показати в Провіднику" })).toBeEnabled();
});

test("personal folders open, change their theme and are never moved unseen", async ({ window }) => {
  await open(window, "Особисте");
  await expect(window.getByRole("button", { expanded: true })).toHaveCount(0);
  await window.getByRole("button", { name: /^Навчання/ }).click();
  await expect(window.getByText("OneDrive › Робочий стіл")).toBeVisible();
  await window.getByRole("button", { name: "Відкрити папку Курсова" }).click();
  expect((await callsOf(window, "open_folder"))[0][1]).toEqual({ folders: ["Users", "a", "Documents"], name: "Курсова" });

  await answerWith(window, "personal_theme", "study");
  await window.setViewportSize({ width: 960, height: 640 });
  await window.getByRole("button", { name: "Дії: Курсова" }).click();
  await window.getByRole("menuitem", { name: "Змінити тему…" }).click();
  // The menu grew, and all of it is still in the window.
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик…" })).toBeInViewport({ ratio: 1 });
  await window.getByRole("menuitemradio", { name: "Репетиторство" }).click();
  expect((await callsOf(window, "set_personal"))[0][1]).toMatchObject({ name: "Курсова", theme: "tutoring" });

  await window.getByRole("button", { name: "Дії: Курсова" }).click();
  await window.getByRole("menuitem", { name: "Перемістити в Кошик…" }).click();
  const move = window.getByRole("dialog").getByRole("button", { name: "Перемістити в Кошик" });
  await expect(move).toBeDisabled();
  await expect(window.getByRole("checkbox", { name: "Я переглянув" })).toBeDisabled(); // not opened yet
  await window.getByRole("dialog").getByRole("button", { name: "Відкрити папку" }).click();
  await window.getByRole("checkbox", { name: "Я переглянув" }).check();
  await move.click();
  expect((await callsOf(window, "recycle_entry"))[0][1]).toMatchObject({ name: "Курсова", reviewed: true });
});

test("a folder is added to the personal ones", async ({ window }) => {
  await open(window, "Особисте");
  await window.getByRole("button", { name: "Додати папку до особистого" }).click();
  await expect(window.getByText("Додано: Репетиторство")).toBeVisible();
  expect((await callsOf(window, "add_personal"))[0][1]).toEqual({ folders: ["Users", "a", "Downloads", "Уроки"] });
});

test("what was not opened for long is looked for by age", async ({ window }) => {
  await open(window, "Давно не відкривав");
  await expect(window.getByText("пам'ятає відкриття лише з")).toBeVisible();
  await window.getByRole("button", { name: "Пів року" }).click();
  await expect(window.getByText("Дата приблизна")).toBeVisible();
  expect((await callsOf(window, "old_things")).map(([, args]) => args.days)).toEqual([365, 182]);
  await window.getByRole("button", { name: "Відкрити: Стара система" }).click();
  expect((await callsOf(window, "open_folder"))[0][1]).toMatchObject({ name: "Стара система" });
  await window.getByRole("button", { name: "Дії: Стара система" }).click();
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик…" })).toBeDisabled();
});

test("games and programs tell when they were started, and are removed where they belong", async ({ window }) => {
  await open(window, "Ігри й програми");
  const row = (name: string) => window.getByRole("listitem").filter({ hasText: name });
  await expect(row("The Witcher")).toContainText("Востаннє грав 2 р. тому, за даними Steam");
  await expect(row("Гра без Steam")).toContainText("Коли запускав, Windows не знає");
  await expect(row("Відеоредактор")).toContainText("Востаннє запускав приблизно 3 міс. тому");
  await expect(row("Месенджер")).toContainText("Запускається разом із Windows");
  await expect(row("Калькулятор")).toHaveCount(0);
  await window.getByRole("button", { name: "Показати дрібні" }).click();
  await expect(row("Калькулятор")).toBeVisible();

  await window.getByRole("button", { name: "Відкрити в Steam: Dota 2" }).click();
  await window.getByRole("button", { name: "Відкрити в Параметрах: Відеоредактор" }).click();
  expect((await callsOf(window, "open_remover")).map(([, args]) => args)).toEqual([{ steam: 570 }, { steam: null }]);

  await row("Dota 2").click({ button: "right" });
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик…" })).toBeDisabled();
});

test("files are looked for by name", async ({ window }) => {
  await open(window, "Великі файли");
  await window.getByRole("searchbox").fill("стрім");
  await expect(window.getByText("Стрім.mp4")).toBeVisible();
  expect((await callsOf(window, "biggest_files")).at(-1)?.[1]).toEqual({ only: null, named: "стрім", all: false });
});

test("big files are listed by kind, and what is not to be touched has its own place", async ({ window }) => {
  await open(window, "Великі файли");
  await expect(window.getByRole("region", { name: /Відео.*3 файли, 16 ГБ/ }).getByRole("listitem")).toHaveCount(3);
  await expect(window.getByText("pagefile.sys")).toHaveCount(0);
  await window.getByRole("button", { name: "Не чіпати (2)" }).click();
  await expect(window.getByRole("region", { name: /Windows/ })).toContainText("pagefile.sys");
  await expect(window.getByRole("region", { name: /Ігри/ })).toContainText("pak01_dir.vpk");
  await expect(window.getByText("Стрім.mp4")).toHaveCount(0);
  await expect(window.getByRole("button", { name: "Вибрати кілька" })).toHaveCount(0);
  await window.getByRole("button", { name: "Показати й менші за 1 ГБ" }).click();
  await expect(window.getByRole("button", { name: "Лише від 1 ГБ" })).toBeVisible();
  expect((await callsOf(window, "biggest_files")).map(([, args]) => args.all)).toEqual([false, true]);
});

test("a search shows what is not to be touched when nothing else is found", async ({ window }) => {
  await open(window, "Великі файли");
  await answerWith(window, "biggest_files", {
    files: [],
    untouchable: (ANSWERS.biggest_files as { untouchable: unknown[] }).untouchable,
  });
  await window.getByRole("searchbox").fill("page");
  await expect(window.getByText("pagefile.sys")).toBeVisible();
  await expect(window.getByRole("button", { name: "Можна переглянути (0)" })).toBeDisabled();
});

test("a personal copy can't be marked among equal files", async ({ window }) => {
  const file = (path: string, keep: boolean, personal: boolean) => ({
    path, folders: [], name: path, modified: NOW, opened: null, keep, personal,
  });
  await answerWith(window, "find_duplicates", {
    spare_bytes: 5, hidden_groups: 0,
    groups: [{ bytes: 5, files: [file("C:\\own.pdf", false, true), file("C:\\copy.pdf", true, false)] }],
  });
  await open(window, "Однакові файли");
  await window.getByRole("button", { name: "Шукати однакові файли" }).click();
  await window.getByRole("button", { name: /2 копії/ }).click();
  await expect(window.getByRole("checkbox", { name: "own.pdf" })).toBeDisabled();
  await expect(window.getByRole("checkbox", { name: "C:\\copy.pdf" }).last()).toBeEnabled();
});

test("folders with thousands of small files are listed and open", async ({ window }) => {
  await open(window, "Багато дрібних");
  await expect(window.getByText("дрібних файлів")).toBeVisible();
  await window.getByRole("button", { name: "Відкрити: Іконки" }).click();
  expect((await callsOf(window, "open_folder"))[0][1]).toEqual({ folders: ["Users", "a", "Pictures"], name: "Іконки" });
  await window.getByRole("button", { name: "Дії: Іконки" }).click();
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик" })).toBeEnabled();
});

test("what grew since an earlier scan is on the first screen and opens", async ({ window }) => {
  const news = window.getByRole("button", { name: "стало на 11,4 ГБ більше" });
  const kinds = window.getByRole("list", { name: "Що займає місце" });
  await expect(news).toBeVisible();
  expect((await news.boundingBox())!.y).toBeGreaterThan((await kinds.boundingBox())!.y);
  const card = window.getByRole("list", { name: "Зміни" });
  await expect(card).toHaveCount(0);
  await news.click();
  await expect(card.getByRole("listitem")).toHaveCount(4);
  await expect(card.getByRole("button", { name: "Backup" })).toBeDisabled();
  await expect(card).toContainText("Counter-Strike 2");
  await card.getByRole("button", { name: "Videos" }).click();
  await expect(window.getByRole("heading", { name: "Що займає місце" })).toBeVisible();
  expect((await callsOf(window, "folder_entries")).at(-1)?.[1]).toEqual({ path: ["Users", "a", "Videos"] });
});

test("a kind of files opens all its files, also the small ones", async ({ window }) => {
  await window.getByRole("list", { name: "Що займає місце" }).getByRole("button", { name: "Відео" }).click();
  await expect(window.getByRole("button", { name: "Лише від 1 ГБ" })).toBeVisible();
  expect((await callsOf(window, "biggest_files")).at(-1)?.[1]).toMatchObject({ only: "video", all: true });
});

test("several files are marked and go together only after a yes", async ({ window }) => {
  await open(window, "Великі файли");
  const box = (name: string) => window.getByRole("checkbox", { name: `Позначити: ${name}` });
  await expect(window.getByRole("checkbox")).toHaveCount(0);
  await window.getByRole("button", { name: "Вибрати кілька" }).click();
  await expect(box("Урок 1.mp4")).toBeDisabled(); // personal
  await box("Стрім.mp4").check();
  await window.getByRole("searchbox").fill("запис");
  await window.getByRole("button", { name: /^Запис екрана/ }).click(); // the row marks too
  await expect(box("Запис екрана.mkv")).toBeChecked();
  await expect(window.getByText("Вибрано: 2 файли, 13 ГБ")).toBeVisible();

  await window.getByRole("button", { name: "Прибрати…" }).click();
  const dialog = window.getByRole("dialog");
  await expect(dialog.getByRole("listitem")).toHaveCount(2);
  await dialog.getByRole("button", { name: "Скасувати" }).click();
  expect(await callsOf(window, "recycle_marked")).toEqual([]);

  await window.getByRole("button", { name: "Прибрати…" }).click();
  await dialog.getByRole("button", { name: "Перемістити в Кошик" }).click();
  await expect(window.getByText("У Кошику: 2 речі, 13 ГБ")).toBeVisible();
  expect((await callsOf(window, "recycle_marked"))[0][1]).toEqual({
    things: [
      { folders: ["Users", "a", "Videos"], name: "Стрім.mp4" },
      { folders: ["Users", "a", "Downloads"], name: "Запис екрана.mkv" },
    ],
  });
  await expect(window.getByRole("checkbox")).toHaveCount(0);

  await window.getByRole("button", { name: "Повернути" }).click();
  await expect(window.getByText("Повернуто: 2 речі, 13 ГБ")).toBeVisible();
  expect((await callsOf(window, "put_back"))[0][1]).toEqual({ at: NOW });
});

test("old things are marked too, and personal ones are not", async ({ window }) => {
  await open(window, "Давно не відкривав");
  await expect(window.getByRole("region", { name: /Папки.*1 папка, 6 ГБ/ })).toContainText("Стара система");
  await expect(window.getByRole("region", { name: /Файли.*1 файл, 2 ГБ/ })).toContainText("film.mkv");
  await expect(window.getByText("Весілля 2023.mp4")).toHaveCount(0); // personal, folded
  await window.getByRole("button", { name: /^Особисте.*1 річ/ }).click();
  await window.getByRole("button", { name: "Вибрати кілька" }).click();
  await expect(window.getByRole("checkbox", { name: "Позначити: Весілля 2023.mp4" })).toBeDisabled();
  await window.getByRole("checkbox", { name: "Позначити: film.mkv" }).check();
  await expect(window.getByText("Вибрано: 1 файл, 2 ГБ")).toBeVisible();
  await window.getByRole("button", { name: "Закінчити вибір" }).click();
  await expect(window.getByText("Вибрано:")).toBeHidden();
});

test("the keys of Windows Explorer mark, remove and end the marking", async ({ window }) => {
  await open(window, "Великі файли");
  await window.keyboard.press("Delete"); // nothing is marked, so nothing is asked
  await window.getByRole("button", { name: "Вибрати кілька" }).click();
  await window.keyboard.press("Control+a");
  await expect(window.getByText("Вибрано: 2 файли")).toBeVisible();
  await window.getByRole("searchbox").press("Delete"); // here it edits the words
  await expect(window.getByRole("dialog")).toBeHidden();
  await window.getByRole("checkbox", { name: "Позначити: Стрім.mp4" }).focus();
  await window.keyboard.press("Delete");
  await expect(window.getByRole("dialog")).toBeVisible();
  await window.keyboard.press("Escape"); // closes only the question
  await expect(window.getByText("Вибрано: 2 файли")).toBeVisible();
  await window.keyboard.press("Escape");
  await expect(window.getByRole("checkbox")).toHaveCount(0);
  expect(await callsOf(window, "recycle_marked")).toEqual([]);
});

test("a file opens from its menu", async ({ window }) => {
  await open(window, "Великі файли");
  await window.getByRole("button", { name: "Дії: Стрім.mp4" }).click();
  await window.getByRole("menuitem", { name: "Відкрити файл" }).click();
  expect((await callsOf(window, "open_file"))[0][1]).toEqual({ folders: ["Users", "a", "Videos"], name: "Стрім.mp4" });
  await answerWith(window, "can_open", false); // a program, for example
  await window.getByRole("button", { name: "Дії: Стрім.mp4" }).click();
  await expect(window.getByRole("menuitem", { name: "Показати в Провіднику" })).toBeVisible();
  await expect(window.getByRole("menuitem", { name: "Відкрити файл" })).toHaveCount(0);
});

test("a past clean-up goes back from the history while the Recycle Bin has it", async ({ window }) => {
  await open(window, "Історія");
  await window.getByRole("button", { name: "Повернути" }).click();
  await expect(window.getByText("Повернуто: 2 речі")).toBeVisible();
  await answerWith(window, "still_in_bin", [[NOW - 600, 0]]);
  await open(window, "Огляд");
  await open(window, "Історія");
  await expect(window.getByText(/1.?243 речі/)).toBeVisible();
  await expect(window.getByRole("button", { name: "Повернути" })).toHaveCount(0);
});

test("the earlier totals are on the first screen while the drive is scanned again", async ({ window }) => {
  await window.evaluate(() => {
    const { answers } = window as unknown as { answers: Record<string, unknown> };
    answers.start_scan = new Promise(() => {}); // a scan that goes on
  });
  await window.getByRole("button", { name: "Сканувати знову" }).click();
  await expect(window.getByRole("progressbar", { name: "Скільки проскановано" })).toBeVisible();
  await expect(window.getByText("Поки що показую минулий результат: сьогодні")).toBeVisible();
  await expect(window.getByRole("list", { name: "Що займає місце" })).toContainText("Відео");
});

test.describe("opened again soon after a scan", () => {
  test.use({ opened: { answers: { open_kept_scan: { at: NOW - 1800, summary: ANSWERS.start_scan } } } });

  test("the drive is not scanned again until asked", async ({ window }) => {
    await expect(window.getByText(/Проскановано сьогодні/)).toBeVisible();
    await expect(window.getByRole("heading", { name: /Можна звільнити/ })).toBeVisible();
    expect(await callsOf(window, "start_scan")).toEqual([]);
    await window.getByRole("button", { name: "Сканувати знову" }).click();
    await expect.poll(async () => (await callsOf(window, "start_scan")).length).toBe(1);
  });
});

test.describe("with the fast mode turned on before", () => {
  test.use({ opened: { kept: { "fast-mode": "on" }, answers: { restart_as_admin: { error: "declined" } } } });

  test("a new scan asks for the rights once, and goes on without them", async ({ window }) => {
    await window.getByRole("button", { name: "Сканувати знову" }).click();
    await expect.poll(async () => (await callsOf(window, "start_scan")).length).toBe(2);
    expect((await callsOf(window, "restart_as_admin")).map(([, args]) => args)).toEqual([{ root: "C:\\" }]);
    await open(window, "Можна прибрати");
    await window.getByRole("button", { name: /Прибирається в інших місцях/ }).click();
    await window.getByRole("button", { name: "Запитати ще раз" }).click();
    await expect(window.getByText("Права адміністратора не надано")).toBeVisible();
    expect(await callsOf(window, "restart_as_admin")).toHaveLength(2);
    await open(window, "Налаштування");
    const fast = window.getByRole("group", { name: "Швидкий режим" });
    await expect(fast.getByRole("button", { name: "Увімкнено" })).toHaveAttribute("aria-pressed", "true");
    await fast.getByRole("button", { name: "Вимкнено" }).click();
    expect(await window.evaluate(() => localStorage.getItem("fast-mode"))).toBe("off");
    // Turned on again, it asks Windows, and a no leaves it off.
    await fast.getByRole("button", { name: "Увімкнено" }).click();
    await expect(window.getByText("Права адміністратора не надано")).toBeVisible();
    await expect(fast.getByRole("button", { name: "Вимкнено" })).toHaveAttribute("aria-pressed", "true");
  });
});

test.describe("started again with administrator rights", () => {
  test.use({ opened: { answers: { asked_to_scan: "C:\\", fast_mode: true, open_kept_scan: { at: NOW, summary: ANSWERS.start_scan } } } });

  test("it scans at once and remembers the fast mode", async ({ window }) => {
    expect(await callsOf(window, "open_kept_scan")).toEqual([]);
    expect(await callsOf(window, "start_scan")).toHaveLength(1);
    expect(await window.evaluate(() => localStorage.getItem("fast-mode"))).toBe("on");
    await open(window, "Налаштування");
    await expect(window.getByRole("group", { name: "Швидкий режим" }).getByRole("button", { name: "Увімкнено" })).toHaveAttribute("aria-pressed", "true");
  });
});

test.describe("the simple version", () => {
  test.use({ opened: { kept: { look: "simple" } } });

  test("everything is on one screen, and each part opens and leads back", async ({ window }) => {
    await expect(window.getByRole("navigation")).toHaveCount(0);
    const row = (name: string) => window.getByRole("listitem").filter({ hasText: name });
    await expect(row("Великі файли")).toContainText("3 файли від 1 ГБ 16 ГБ");
    await expect(row("Давно не відкривав")).toContainText("12 ГБ");
    await expect(row("Ігри й програми")).toContainText("3 гри, найдавніше грав 2 р. тому 101 ГБ");
    for (const [button, title] of [
      ["Переглянути і прибрати", "Можна прибрати"],
      ["Великі файли", "Великі файли"],
      ["Давно не відкривав", "Давно не відкривав"],
      ["Ігри й програми", "Ігри й програми"],
      ["Однакові файли", "Однакові файли"],
      ["Історія", "Історія"],
      ["Налаштування", "Налаштування"],
    ]) {
      await window.getByRole("button", { name: button }).click();
      await expect(window.getByRole("heading", { level: 1, name: title })).toBeVisible();
      await window.getByRole("button", { name: "Назад" }).click();
    }
    for (const size of [{ width: 960, height: 640 }, { width: 2560, height: 1400 }]) {
      await window.setViewportSize(size);
      const over = await window.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(over).toBeLessThanOrEqual(0);
    }
  });

  test("the sums stay when the person comes back", async ({ window }) => {
    const row = (name: string) => window.getByRole("listitem").filter({ hasText: name });
    await expect(row("Ігри й програми")).toContainText("101 ГБ");
    await window.getByRole("button", { name: "Історія" }).click();
    await window.evaluate(() => {
      const { answers } = window as unknown as { answers: Record<string, unknown> };
      answers.installed_programs = answers.biggest_files = answers.old_things = new Promise(() => {}); // counting again
    });
    await window.getByRole("button", { name: "Назад" }).click();
    await expect(row("Ігри й програми")).toContainText("101 ГБ");
    await expect(row("Великі файли")).toContainText("16 ГБ");
    await expect(row("Давно не відкривав")).toContainText("12 ГБ");
  });

  test("the buttons stay where they are when the sum comes", async ({ window }) => {
    const button = window.getByRole("button", { name: "Великі файли" });
    const place = async () => (await button.boundingBox())?.y;
    const after = await place();
    await window.evaluate(() => {
      const { answers } = window as unknown as { answers: Record<string, unknown> };
      answers.cleanup_plan = new Promise(() => {}); // still counting
    });
    await window.getByRole("button", { name: "Сканувати знову" }).click();
    await expect(window.getByText("Рахую, що можна звільнити")).toBeVisible();
    expect(await place()).toBe(after);
  });

  test("the choice of the version is remembered", async ({ window }) => {
    await window.getByRole("button", { name: "Налаштування" }).click();
    await window.getByRole("button", { name: "Повна" }).click();
    await expect(window.getByRole("navigation")).toBeVisible();
    expect(await window.evaluate(() => localStorage.getItem("look"))).toBe("full");
    await window.getByRole("button", { name: "Проста" }).click();
    await expect(window.getByRole("navigation")).toHaveCount(0);
    expect(await window.evaluate(() => localStorage.getItem("look"))).toBe("simple");
  });
});
