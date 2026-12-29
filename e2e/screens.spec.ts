import { callsOf, expect, FILM, SPARE, test } from "./window.ts";

const VIEWS = ["Огляд", "Карта диска", "Найбільше", "Можна прибрати", "Однакові файли", "Історія"];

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
