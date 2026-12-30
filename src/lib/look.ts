const KEY = "look";

/** Whether the person chose the full version, with every screen in the menu; the simple one until they do. */
export function savedFull(): boolean {
  try {
    return localStorage.getItem(KEY) === "full";
  } catch {
    return false;
  }
}

export function keepFull(full: boolean): void {
  try {
    localStorage.setItem(KEY, full ? "full" : "simple");
  } catch {
    // Not remembered, but the choice still holds until the program closes.
  }
}
