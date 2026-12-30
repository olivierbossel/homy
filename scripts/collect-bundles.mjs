#!/usr/bin/env node
// Gathers what `tauri build` made into one folder, under names that say what they are for:
//   node scripts/collect-bundles.mjs <bundle folder> <name> <target> <out>
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { PLACES, read } from "./version.mjs";

const KINDS = { deb: ".deb", appimage: ".AppImage", dmg: ".dmg", nsis: ".exe" };
/** What an installed app downloads to replace itself, when the build signed it. */
const UPDATES = { appimage: ".AppImage", macos: ".app.tar.gz", nsis: ".exe" };

/** The installers in a bundle folder. */
export function installers(bundle) {
  return readdirSync(bundle).flatMap((kind) =>
    readdirSync(path.join(bundle, kind))
      .filter((f) => KINDS[kind] && f.endsWith(KINDS[kind]))
      .map((f) => ({ kind, extension: KINDS[kind], file: path.join(bundle, kind, f) })),
  );
}

/** The signatures of update files, and the update files that aren't installers too. */
export function updates(bundle) {
  return readdirSync(bundle).flatMap((kind) => {
    const extension = UPDATES[kind];
    if (!extension) return [];
    const files = readdirSync(path.join(bundle, kind));
    return files
      .filter((f) => f.endsWith(extension) && files.includes(`${f}.sig`))
      .flatMap((f) => {
        const file = path.join(bundle, kind, f);
        const signature = { extension: `${extension}.sig`, file: `${file}.sig` };
        return KINDS[kind] === extension ? [signature] : [{ extension, file }, signature];
      });
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [bundle, name, target, out] = process.argv.slice(2);
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const version = read(root).find((f) => f.file === PLACES[0][0]).version;
  const found = installers(bundle);
  if (!found.length) throw new Error(`no installer in ${bundle}`);
  mkdirSync(out, { recursive: true });
  for (const { file, extension } of [...found, ...updates(bundle)]) {
    const to = path.join(out, `${name}-${version}-${target}${extension}`);
    cpSync(file, to);
    console.log(to);
  }
}
