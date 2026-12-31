import { expect, test } from "vitest";
import { byCategory } from "./categories";
import type { Kind } from "./classes";

const file = (kind: Kind, bytes: number) => ({ bytes, class: { kind, safety: "review" as const, what: "" } });

test("files go under their groups, the one that takes the most first", () => {
  const film = file("video", 5);
  const music = file("music", 4);
  const photo = file("pictures", 3);
  expect(byCategory([film, music, photo])).toEqual([
    { category: "files", bytes: 7, files: [music, photo] },
    { category: "video", bytes: 5, files: [film] },
  ]);
});
