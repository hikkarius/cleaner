import { answerWith, callsOf, expect, FILM, SPARE, test } from "./window.ts";

const VIEWS = ["Огляд", "Карта диска", "Найбільше", "Давно не відкривав", "Особисте", "Можна прибрати", "Однакові файли", "Історія"];

for (const theme of ["dark", "light"]) {
  // The smallest window the program allows, and a big screen.
  for (const [width, height] of [
    [960, 640],
    [2560, 1400],
  ]) {
    test(`every screen fits ${width}×${height}, ${theme}`, async ({ window }) => {
      await window.setViewportSize({ width, height });
      if (theme === "light") await window.getByRole("button", { name: "Світла тема" }).click();
      for (const name of VIEWS) {
        await window.getByRole("navigation").getByRole("button", { name }).click();
        await expect(window.getByRole("heading").first()).toBeVisible();
        const over = await window.evaluate(() => document.documentElement.scrollWidth - innerWidth);
        expect(over, `${name} is wider than the window`).toBeLessThanOrEqual(0);
      }
    });
  }
}

test("nothing goes to the Recycle Bin before the person confirms", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Можна прибрати" }).click();
  await expect(window.getByRole("region", { name: "Це краще прибрати в самих програмах" })).toContainText("Spotify");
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

test("one copy of equal files always stays", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Однакові файли" }).click();
  await window.getByRole("button", { name: "Шукати однакові файли" }).click();
  const spare = window.getByRole("checkbox", { name: SPARE });
  const film = window.getByRole("checkbox", { name: FILM });
  await expect(spare).not.toBeChecked();
  await window.getByRole("button", { name: "Позначити зайві" }).click();
  await expect(spare).toBeChecked();
  await expect(film).toBeDisabled();

  await window.getByRole("button", { name: "Прибрати…" }).click();
  expect(await callsOf(window, "recycle_duplicates")).toEqual([]);
  await window.getByRole("dialog").getByRole("button", { name: "Перемістити в Кошик" }).click();
  await expect(window.getByText(/У Кошику: 1 копія/)).toBeVisible();
  expect((await callsOf(window, "recycle_duplicates"))[0][1]).toEqual({ paths: [SPARE] });
});

test("a part of Windows can't be picked, and the menu says so", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Карта диска" }).click();
  await window.getByRole("button", { name: "Windows", exact: false }).first().click({ button: "right" });
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик…" })).toBeDisabled();
  await expect(window.getByRole("menuitem", { name: "Показати в Провіднику" })).toBeEnabled();
});

test("personal folders open, change their theme and are never moved unseen", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Особисте" }).click();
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
  await window.getByRole("checkbox", { name: "Я переглянув" }).check();
  await move.click();
  expect((await callsOf(window, "recycle_entry"))[0][1]).toMatchObject({ name: "Курсова", reviewed: true });
});

test("a folder is added to the personal ones", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Особисте" }).click();
  await window.getByRole("button", { name: "Додати папку до особистого" }).click();
  await expect(window.getByText("Додано: Репетиторство")).toBeVisible();
  expect((await callsOf(window, "add_personal"))[0][1]).toEqual({ folders: ["Users", "a", "Downloads", "Уроки"] });
});

test("what was not opened for long is looked for by age", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Давно не відкривав" }).click();
  await expect(window.getByText("пам'ятає відкриття лише з")).toBeVisible();
  await window.getByRole("button", { name: "Пів року" }).click();
  await expect(window.getByText("Дата приблизна")).toBeVisible();
  expect((await callsOf(window, "old_things")).map(([, args]) => args.days)).toEqual([365, 182]);
  await window.getByRole("button", { name: "Відкрити: Стара система" }).click();
  expect((await callsOf(window, "open_folder"))[0][1]).toMatchObject({ name: "Стара система" });
  await window.getByRole("button", { name: "Дії: Стара система" }).click();
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик…" })).toBeDisabled();
});

test("files are looked for by name", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Найбільше" }).click();
  await window.getByRole("searchbox").fill("стрім");
  await expect(window.getByText("Стрім.mp4")).toBeVisible();
  expect((await callsOf(window, "biggest_files")).at(-1)?.[1]).toEqual({ only: null, named: "стрім" });
});

test("folders with thousands of small files are listed and open", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Найбільше" }).click();
  await window.getByRole("button", { name: "Багато дрібних" }).click();
  await expect(window.getByText("дрібних файлів")).toBeVisible();
  await window.getByRole("button", { name: "Відкрити: Іконки" }).click();
  expect((await callsOf(window, "open_folder"))[0][1]).toEqual({ folders: ["Users", "a", "Pictures"], name: "Іконки" });
  await window.getByRole("button", { name: "Дії: Іконки" }).click();
  await expect(window.getByRole("menuitem", { name: "Перемістити в Кошик" })).toBeEnabled();
});

test("what grew since an earlier scan is on the first screen and opens", async ({ window }) => {
  const card = window.getByRole("region", { name: "стало на 11,4 ГБ більше" });
  await expect(card.getByRole("listitem")).toHaveCount(3);
  await expect(card.getByRole("button", { name: "Backup" })).toBeDisabled();
  await card.getByRole("button", { name: "Усі зміни (4)" }).click();
  await expect(card).toContainText("Counter-Strike 2");
  await card.getByRole("button", { name: "Videos" }).click();
  await expect(window.getByRole("heading", { name: "Карта диска" })).toBeVisible();
  expect((await callsOf(window, "folder_entries")).at(-1)?.[1]).toEqual({ path: ["Users", "a", "Videos"] });
});

test("several files are marked and go together only after a yes", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Найбільше" }).click();
  const box = (name: string) => window.getByRole("checkbox", { name: `Позначити: ${name}` });
  await expect(window.getByRole("checkbox")).toHaveCount(0);
  await window.getByRole("button", { name: "Вибрати кілька" }).click();
  await expect(box("Урок 1.mp4")).toBeDisabled(); // personal
  await expect(box("pak01_dir.vpk")).toBeDisabled(); // a game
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
});

test("old things are marked too, and personal ones are not", async ({ window }) => {
  await window.getByRole("navigation").getByRole("button", { name: "Давно не відкривав" }).click();
  await window.getByRole("button", { name: "Вибрати кілька" }).click();
  await expect(window.getByRole("checkbox", { name: "Позначити: Весілля 2023.mp4" })).toBeDisabled();
  await window.getByRole("checkbox", { name: "Позначити: film.mkv" }).check();
  await expect(window.getByText("Вибрано: 1 файл, 2 ГБ")).toBeVisible();
  await window.getByRole("button", { name: "Закінчити вибір" }).click();
  await expect(window.getByText("Вибрано:")).toBeHidden();
});
