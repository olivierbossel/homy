// Turns the stack of a crash in the built app into files and lines of the source.
//   node scripts/symbolicate.mjs <folder of source maps> < stack.txt
// The maps are in each release (homy-web-source-maps-<version>.tar.gz), in the Docker image
// (/app/source-maps) and, after a build, in apps/homy/dist-maps. The stack may be pasted as it is
// in the logs, JSON included. See docs/debugging.md.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { SourceMap } from "node:module";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

/** Every `file.js:line:column` of `text` replaced by where it is in the source. */
export function symbolicate(text, dir) {
  const files = readdirSync(dir, { recursive: true }).map(String);
  const maps = new Map();
  const mapOf = (file) => {
    if (!maps.has(file)) {
      const found = files.find((f) => basename(f) === `${file}.map`);
      maps.set(
        file,
        found ? new SourceMap(JSON.parse(readFileSync(join(dir, found), "utf8"))) : null,
      );
    }
    return maps.get(file);
  };
  return text.replace(/[\w./-]*?([\w.-]+\.js):(\d+):(\d+)/g, (all, file, line, column) => {
    const at = mapOf(file)?.findEntry(Number(line) - 1, Number(column) - 1);
    if (!at?.originalSource) return all;
    const source = at.originalSource.replace(/^(?:\.\.?\/)+/, "");
    return `${source}:${at.originalLine + 1}:${at.originalColumn + 1}`;
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dir = process.argv[2];
  if (!dir || !existsSync(dir)) {
    console.error("usage: node scripts/symbolicate.mjs <folder of source maps> < stack.txt");
    process.exit(2);
  }
  process.stdout.write(symbolicate(readFileSync(0, "utf8"), dir));
}
