import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// One version for the whole program: package.json, the Cargo workspace and CHANGELOG.md must agree.
const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

describe("version", () => {
  const version = JSON.parse(read("package.json")).version as string;

  it("is the same in Cargo.toml", () => {
    const cargo = read("Cargo.toml").match(/\[workspace\.package\][^[]*?version = "([^"]+)"/s);
    expect(cargo?.[1]).toBe(version);
  });

  it("has a section in CHANGELOG.md", () => {
    expect(read("CHANGELOG.md")).toContain(`## [${version}]`);
  });

  it("is taken by Tauri from package.json", () => {
    expect(JSON.parse(read("src-tauri/tauri.conf.json")).version).toBe("../package.json");
  });
});
