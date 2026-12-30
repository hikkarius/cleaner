/** The screens of the program; all of them open from `home` and lead back to it. */
export type View =
  | "home"
  | "clean"
  | "files"
  | "programs"
  | "old"
  | "twins"
  | "map"
  | "personal"
  | "changes"
  | "crowded"
  | "history"
  | "settings";

/** What a screen is called, on the button that opens it and at its top, and what it is for in a line under that. */
export const SCREENS: Record<Exclude<View, "home">, { name: string; about: string }> = {
  clean: { name: "Можна прибрати", about: "Те, що програми створять знову, і те, що ти сам позначиш. Усе йде в Кошик." },
  files: { name: "Великі файли", about: "Найбільші файли на диску. Відкрий і глянь, перш ніж прибирати." },
  programs: { name: "Ігри й програми", about: "Скільки займає кожна гра й програма і коли ти її запускав." },
  old: { name: "Давно не відкривав", about: "Те, чого ти давно не чіпав. Давнє не означає непотрібне: спершу переглянь." },
  twins: { name: "Однакові файли", about: "Кілька копій того самого. Зайві можна прибрати, одна завжди лишиться." },
  map: { name: "Карта диска", about: "Що займає найбільше місця. Натисни, щоб побачити, що всередині." },
  personal: { name: "Особисте", about: "Твої файли. Програма ніколи не пропонує їх прибрати: спершу відкрий папку й переглянь." },
  changes: { name: "Що змінилось", about: "Які папки виросли, а які зменшились порівняно з давнішим скануванням." },
  crowded: { name: "Багато дрібних", about: "Папки, де понад 3000 маленьких файлів: вони довше копіюються, і антивірус працює довше." },
  history: { name: "Історія", about: "Що ти прибрав. Поки воно в Кошику, його можна повернути." },
  settings: { name: "Налаштування", about: "" },
};

/** Screens that are needed less often: small buttons at the bottom of `home`. */
export const MORE = [
  { view: "map", icon: "map" },
  { view: "personal", icon: "person" },
  { view: "changes", icon: "changes" },
  { view: "crowded", icon: "folder" },
] as const;

/** Whether the screen shows the scanned drive, so it matters which one and when it was scanned. */
export const isOfDrive = (view: View): boolean => view !== "history" && view !== "settings";
