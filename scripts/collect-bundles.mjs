#!/usr/bin/env node
// Gathers what `tauri build` made into one folder, under names that say what they are for:
//   node scripts/collect-bundles.mjs <bundle folder> <name> <target> <out>
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { PLACES, read } from "./version.mjs";

const KINDS = { deb: ".deb", appimage: ".AppImage", dmg: ".dmg", nsis: ".exe" };

/** The installers in a bundle folder. */
export function installers(bundle) {
  return readdirSync(bundle).flatMap((kind) =>
    readdirSync(path.join(bundle, kind))
      .filter((f) => KINDS[kind] && f.endsWith(KINDS[kind]))
      .map((f) => ({ kind, extension: KINDS[kind], file: path.join(bundle, kind, f) })),
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [bundle, name, target, out] = process.argv.slice(2);
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const version = read(root).find((f) => f.file === PLACES[0][0]).version;
  const found = installers(bundle);
  if (!found.length) throw new Error(`no installer in ${bundle}`);
  mkdirSync(out, { recursive: true });
  for (const { file, extension } of found) {
    const to = path.join(out, `${name}-${version}-${target}${extension}`);
    cpSync(file, to);
    console.log(to);
  }
}
