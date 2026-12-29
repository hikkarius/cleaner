// Gives this build its own number, so installed copies see it as newer: major and minor stay as in
// package.json, the last number is the one given. Run by release.yml: node scripts/set-version.mjs 12
import { readFileSync, writeFileSync } from "node:fs";

const build = process.argv[2];
if (!/^\d+$/.test(build ?? "")) throw new Error("Give the build number");

const packagePath = new URL("../package.json", import.meta.url);
const cargoPath = new URL("../Cargo.toml", import.meta.url);
const text = readFileSync(packagePath, "utf8");
const old = JSON.parse(text).version;
const version = [...old.split(".").slice(0, 2), build].join(".");

/** Replaces the one place where the version stands, or fails. */
function replace(path, content, before, after) {
  if (content.split(before).length !== 2) throw new Error(`Expected one ${before} in ${path.pathname}`);
  writeFileSync(path, content.replace(before, after));
}

replace(packagePath, text, `"version": "${old}"`, `"version": "${version}"`);
replace(cargoPath, readFileSync(cargoPath, "utf8"), `\nversion = "${old}"`, `\nversion = "${version}"`);
console.log(version);
