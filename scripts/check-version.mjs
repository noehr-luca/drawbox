// Checks that every place holding the app version agrees, and (optionally)
// that it matches a release tag:
//
//   node scripts/check-version.mjs            versions agree
//   node scripts/check-version.mjs v1.2.3     ... and equal the tag
//
// The version lives in package.json, src-tauri/tauri.conf.json and the
// [workspace.package] table of Cargo.toml (and therefore Cargo.lock).
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => readFileSync(join(root, p), "utf8");

const versions = {
  "package.json": JSON.parse(read("package.json")).version,
  "src-tauri/tauri.conf.json": JSON.parse(read("src-tauri/tauri.conf.json")).version,
  "Cargo.toml": read("Cargo.toml").match(/\[workspace\.package\][^[]*?\nversion = "([^"]+)"/)?.[1],
};
for (const crate of ["drawing-core", "drawing-mcp", "drawing-app"]) {
  versions[`Cargo.lock (${crate})`] = read("Cargo.lock").match(new RegExp(`name = "${crate}"\\nversion = "([^"]+)"`))?.[1];
}

const tag = process.argv[2];
if (tag) versions[`tag ${tag}`] = tag.replace(/^v/, "");

const distinct = new Set(Object.values(versions));
if (distinct.size !== 1 || distinct.has(undefined)) {
  console.error("Version mismatch:");
  for (const [where, v] of Object.entries(versions)) console.error(`  ${where}: ${v ?? "(not found)"}`);
  process.exit(1);
}
console.log(`version ${[...distinct][0]} everywhere`);
