/** The screens of the program. */
export type View =
  | "home"
  | "map"
  | "files"
  | "crowded"
  | "programs"
  | "clean"
  | "old"
  | "twins"
  | "personal"
  | "history"
  | "settings";

/** What a screen is called, in the menu, on its tab and at its top. */
export const NAMES: Record<View, string> = {
  home: "Огляд",
  map: "Карта",
  files: "Великі файли",
  crowded: "Багато дрібних",
  programs: "Ігри й програми",
  clean: "Можна прибрати",
  old: "Давно не відкривав",
  twins: "Однакові файли",
  personal: "Особисте",
  history: "Історія",
  settings: "Налаштування",
};

/** A line of the full version's menu; its screens are tabs when there are several. */
type Section = { title: string; icon: string; views: View[] };

export const SECTIONS: Section[] = [
  { title: NAMES.home, icon: "home", views: ["home"] },
  { title: "Що займає місце", icon: "map", views: ["map", "files", "crowded", "programs"] },
  { title: "Прибирання", icon: "clean", views: ["clean", "old", "twins"] },
  { title: NAMES.personal, icon: "person", views: ["personal"] },
  { title: NAMES.history, icon: "history", views: ["history"] },
];

export const SETTINGS: Section = { title: NAMES.settings, icon: "gear", views: ["settings"] };

export const sectionOf = (view: View): Section => SECTIONS.find(({ views }) => views.includes(view)) ?? SETTINGS;

/** Whether the screen shows the scanned drive, so it matters which one and when it was scanned. */
export const isOfDrive = (view: View): boolean => view !== "history" && view !== "settings";
