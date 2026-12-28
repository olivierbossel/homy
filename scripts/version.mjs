#!/usr/bin/env node
// One version for the server and every app.
//   node scripts/version.mjs                 print it, and fail when a file has another one
//   node scripts/version.mjs --tag v1.2.3    also fail when the tag isn't that version (releases)
//   node scripts/version.mjs 1.2.3           set it everywhere
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const json = /^( {2}"version": ")([^"]+)(")/m;
const cargo = /^(version = ")([^"]+)(")/m;
const plist = (key) => new RegExp(`(<key>${key}</key>\\s*<string>)([^<]+)(</string>)`);
/** Homy's own crates in a lockfile that follow the version (the native plugins don't ship alone). */
const lock =
  /^(name = "homy(?:-(?:ai|api|core|db|jobs|logs|models|storage|tunnel|server-app))?"\nversion = ")([^"]+)(")/gm;

/** Where the version is written; the first is the reference. Three groups: before, version, after. */
export const PLACES = [
  ["server/Cargo.toml", cargo],
  ["server/Cargo.lock", lock],
  ["apps/homy/package.json", json],
  ["apps/homy/src-tauri/Cargo.toml", cargo],
  ["apps/homy/src-tauri/Cargo.lock", lock],
  ["apps/homy/src-tauri/tauri.conf.json", json],
  ["apps/homy/src-tauri/gen/apple/project.yml", /(CFBundleShortVersionString: )(\S+)()/],
  ["apps/homy/src-tauri/gen/apple/project.yml", /(CFBundleVersion: ")([^"]+)(")/],
  ["apps/homy/src-tauri/gen/apple/homy_iOS/Info.plist", plist("CFBundleShortVersionString")],
  ["apps/homy/src-tauri/gen/apple/homy_iOS/Info.plist", plist("CFBundleVersion")],
  ["apps/server/package.json", json],
  ["apps/server/src-tauri/Cargo.toml", cargo],
  ["apps/server/src-tauri/Cargo.lock", lock],
  ["apps/server/src-tauri/tauri.conf.json", json],
  ["packages/api-client/package.json", json],
  ["packages/core/package.json", json],
];

const all = (re) => new RegExp(re.source, re.flags.includes("g") ? re.flags : `${re.flags}g`);

/** Every version found: `{ file, version }`, with `version: null` where the pattern finds none. */
export function read(root) {
  return PLACES.flatMap(([file, re]) => {
    const found = [...readFileSync(path.join(root, file), "utf8").matchAll(all(re))];
    return found.length ? found.map((m) => ({ file, version: m[2] })) : [{ file, version: null }];
  });
}

/** What is wrong: files that differ from the reference, and a tag that isn't the version. */
export function problems(found, tag) {
  const { version } = found[0];
  const out = found
    .filter((f) => f.version !== version)
    .map((f) => `${f.file} has ${f.version ?? "no version"}, server/Cargo.toml has ${version}`);
  if (tag !== undefined && tag !== `v${version}`) out.push(`the tag ${tag} isn't v${version}`);
  return [...new Set(out)];
}

/** Numbers only: Windows installers and the App Store take nothing else. */
export const valid = (v) => /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(v);

export function write(root, version) {
  for (const [file, re] of PLACES) {
    const at = path.join(root, file);
    const text = readFileSync(at, "utf8");
    writeFileSync(
      at,
      text.replace(re, (_, before, __, after) => `${before}${version}${after}`),
    );
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const [arg, tag] = process.argv.slice(2);
  if (arg && arg !== "--tag") {
    if (!valid(arg)) {
      console.error(`"${arg}" is not a version like 1.2.3`);
      process.exit(64);
    }
    write(root, arg);
  }
  const found = read(root);
  const wrong = problems(found, arg === "--tag" ? (tag ?? "") : undefined);
  for (const w of wrong) console.error(w);
  console.log(found[0].version);
  process.exit(wrong.length ? 1 : 0);
}
