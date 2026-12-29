import { expect, test } from "./window.ts";
test("probe the row menu", async ({ window }) => {
  const log: string[] = [];
  window.on("console", (m) => log.push(m.text()));
  await window.evaluate(() => {
    for (const t of ["pointerdown", "pointerup", "contextmenu", "beforetoggle", "toggle", "resize", "scroll", "keydown", "blur"])
      window.addEventListener(t, (e) => console.log(t, e.target === window ? "window" : (e.target as HTMLElement).outerHTML?.slice(0, 160), (e as ToggleEvent).newState ?? "", performance.now() | 0), true);
  });
  await window.getByRole("navigation").getByRole("button", { name: "Карта диска" }).click();
  await window.getByRole("button", { name: "Windows", exact: false }).first().click({ button: "right" });
  await window.waitForTimeout(200);
  const shown = await window.getByRole("menuitem", { name: "Перемістити в Кошик…" }).isVisible();
  if (!shown) console.log(log.join("\n"), await window.locator("main").ariaSnapshot());
  expect(shown).toBe(true);
});
