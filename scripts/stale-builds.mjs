// Old builds of Homy's crates in cargo's `target/<profile>/build/<crate>/<hash>` folders: each
// change of a dependency or a flag leaves the previous one behind, hundreds of MB a time.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

/**
 * `cargo build`, `cargo test` of a crate and of the workspace each have their own, all in use, that
 * nothing here tells apart (their libraries have other features).
 */
const KEEP = 3;

/** The folders to delete: of each target (library, tests, binary) and features, all but the newest. */
export function staleUnits(build) {
  if (!existsSync(build)) return [];
  const same = new Map();
  for (const crate of readdirSync(build).filter((n) => /^homy-/.test(n))) {
    for (const hash of readdirSync(join(build, crate))) {
      const unit = join(build, crate, hash);
      const prints = join(unit, "fingerprint");
      if (!existsSync(prints)) continue;
      const json = readdirSync(prints).filter((f) => f.endsWith(".json"));
      const stamp = join(prints, "invoked.timestamp");
      if (json.length !== 1 || !existsSync(stamp)) continue;
      // A build script's run has no features in its file: which one is in use can't be told.
      if (/^run-build-script/.test(json[0])) continue;
      const { features, target, profile, path, compile_kind } = JSON.parse(
        readFileSync(join(prints, json[0]), "utf8"),
      );
      const key = JSON.stringify([crate, json[0], features, target, profile, path, compile_kind]);
      same.set(key, [...(same.get(key) ?? []), { unit, at: statSync(stamp).mtimeMs }]);
    }
  }
  return [...same.values()].flatMap((units) =>
    units
      .sort((a, b) => b.at - a.at)
      .slice(KEEP)
      .map((u) => u.unit),
  );
}

/**
 * The incremental caches to delete: of each crate, all but the newest. The lint, the server and the
 * tests each have their own.
 */
export function staleIncremental(dir, keep = 4) {
  if (!existsSync(dir)) return [];
  const same = new Map();
  for (const name of readdirSync(dir)) {
    const crate = name.replace(/-[^-]*$/, "");
    const path = join(dir, name);
    same.set(crate, [...(same.get(crate) ?? []), { path, at: statSync(path).mtimeMs }]);
  }
  return [...same.values()].flatMap((all) =>
    all
      .sort((a, b) => b.at - a.at)
      .slice(keep)
      .map((c) => c.path),
  );
}

/** Whether a program of `lsof -d cwd -Fn` works in this folder or below it. */
export function worksIn(lsof, folder) {
  return lsof.split("\n").some((l) => l === `n${folder}` || l.startsWith(`n${folder}/`));
}
