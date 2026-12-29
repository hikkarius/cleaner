import { getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "dark" | "light";

const KEY = "theme";

/** The theme the person chose last; dark until they choose. */
export function savedTheme(): Theme {
  try {
    return localStorage.getItem(KEY) === "light" ? "light" : "dark";
  } catch {
    return "dark";
  }
}

/** Paints the page and the window's title bar. */
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  try {
    // Only the title bar depends on this, so a refusal does no harm.
    getCurrentWindow()
      .setTheme(theme)
      .catch(() => {});
  } catch {
    // Outside the Tauri window there is no title bar.
  }
}

/** Changes the theme and remembers it for the next start. */
export function chooseTheme(theme: Theme): void {
  applyTheme(theme);
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    // Not remembered, but the choice still holds until the program closes.
  }
}
