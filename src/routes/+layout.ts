import "../app.css";
import { applyTheme, savedTheme } from "#lib/theme.ts";

// Tauri has no Node.js server, so the app is a single page (adapter-static, fallback index.html).
// See https://v2.tauri.app/start/frontend/sveltekit/
export const ssr = false;

/** Before the first paint, so the window never flashes in the other theme. */
export function load() {
  applyTheme(savedTheme());
}
