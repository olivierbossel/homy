// Dependency check (see CLAUDE.md "Dependencies"): what can be updated, and known advisories.
//   node scripts/deps.mjs    reports only, changes nothing
// Covers the pnpm workspace, the server's Cargo workspace and the Tauri app's Cargo crate.
// Rust: compatible updates (`cargo update`) and newer major versions of direct dependencies.
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const run = (cmd, args, cwd = root) => {
  const r = spawnSync(cmd, args, { cwd, encoding: "utf8", maxBuffer: 64 * 1024 ** 2 });
  return { ok: r.status === 0, out: `${r.stdout ?? ""}${r.stderr ?? ""}`, missing: !!r.error };
};
const title = (s) => console.log(`\n== ${s}`);

// ---------------------------------------------------------------- JavaScript
title("pnpm: outdated packages (current → latest)");
const outdated = run("pnpm", ["outdated", "-r", "--format", "json"]);
try {
  const rows = Object.entries(JSON.parse(outdated.out || "{}"));
  if (rows.length === 0) console.log("everything is on its latest version");
  for (const [name, p] of rows.sort()) {
    const major = p.current?.split(".")[0] !== p.latest?.split(".")[0] ? "  MAJOR" : "";
    const where = (p.dependentPackages ?? []).map((d) => d.name).join(", ");
    console.log(`${name}: ${p.current} → ${p.latest}${major}${where ? `  (${where})` : ""}`);
  }
} catch {
  console.log(outdated.out.trim());
}

title("pnpm: advisories");
console.log(run("pnpm", ["audit", "--prod"]).out.trim());

// ---------------------------------------------------------------- Rust
/** Direct dependencies named in the Cargo.toml files under `dir`. */
const directDeps = (dir) => {
  const names = new Set();
  const tomls = [join(dir, "Cargo.toml")];
  const crates = join(dir, "crates");
  if (existsSync(crates))
    for (const c of readdirSync(crates)) tomls.push(join(crates, c, "Cargo.toml"));
  for (const t of tomls.filter(existsSync)) {
    let inDeps = false;
    for (const line of readFileSync(t, "utf8").split("\n")) {
      const section = line.match(/^\[(.+)\]/);
      if (section) inDeps = /dependencies$/.test(section[1]);
      else if (inDeps) {
        const m = line.match(/^([A-Za-z0-9_-]+)\s*=/);
        if (m) names.add(m[1]);
      }
    }
  }
  return names;
};

for (const [label, dir] of [
  ["server", join(root, "server")],
  ["Tauri app", join(root, "apps", "homy", "src-tauri")],
]) {
  if (!existsSync(join(dir, "Cargo.toml"))) continue;
  const direct = directDeps(dir);
  const out = run("cargo", ["update", "--dry-run", "--verbose"], dir).out.split("\n");
  title(`cargo (${label}): compatible updates`);
  const updating = out.filter((l) => /^\s*Updating \S+ v/.test(l));
  console.log(updating.length ? `${updating.length} packages (run \`cargo update\`)` : "none");
  for (const l of updating) {
    const name = l.trim().split(" ")[1];
    if (direct.has(name)) console.log(`  ${l.trim()}`);
  }
  title(`cargo (${label}): newer major versions of direct dependencies`);
  const majors = out
    .filter((l) => /Unchanged .* \(available: /.test(l))
    .filter((l) => direct.has(l.trim().split(" ")[1]));
  console.log(majors.length ? majors.map((l) => `  ${l.trim()}`).join("\n") : "none");
  title(`cargo (${label}): advisories`);
  const audit = run("cargo", ["audit", "--quiet"], dir);
  console.log(
    audit.missing
      ? "cargo-audit isn't installed: cargo install cargo-audit"
      : audit.out.trim() || "none",
  );
}

title("toolchains");
console.log(run("rustup", ["check"]).out.trim());
console.log(`node ${process.version}, pnpm ${run("pnpm", ["--version"]).out.trim()}`);
