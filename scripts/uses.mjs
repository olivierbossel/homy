// What the test pickers (`e2e-related.mjs`, `server-related.mjs`) know about files that no test is
// named after: who uses a server module, what only declares modules, what is generated.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** Made by `pnpm gen:api` from the server, whose files choose the tests. CI checks they match. */
export const isGenerated = (file) =>
  /^packages\/api-client\/(openapi\.json|src\/schema\.d\.ts)$/.test(file);

// With an attribute above it (`#[cfg(…)]`), a declaration is more than that.
const DECLARES = /^(?:pub(?:\([^)]*\))? )?mod \w+;[ \t]*\n/gm;
/** The files that can hold declarations: Rust, and the list of what `packages/core` exports. */
export const declares = (file) => file.endsWith(".rs") || file === "packages/core/src/index.ts";
/** The declarations of such a file, and the rest of it. */
export function declarations(text) {
  const found = [];
  const lists = text.replace(/^export \* from "[^"]+";\n/gm, (line) => {
    found.push(line.trim());
    return "";
  });
  const rest = lists.replace(DECLARES, (line, at) => {
    if (/#\[[^\n]*\]\s*\n$/.test(lists.slice(0, at))) return line;
    found.push(line.trim());
    return "";
  });
  return { found: found.sort(), rest };
}

/** Whether two versions of a file differ only by the modules they declare. */
export const onlyDeclares = (before, after) =>
  before !== after && declarations(before).rest === declarations(after).rest;

/** Beyond this many files, "who uses it" is everybody. */
const MANY = 8;

/** The sources of the server's crates, `{ path: text }`. */
export function serverSources(root) {
  const out = {};
  const crates = join(root, "server", "crates");
  for (const crate of readdirSync(crates)) {
    const src = join(crates, crate, "src");
    for (const f of readdirSync(src, { recursive: true }))
      if (f.endsWith(".rs"))
        out[`server/crates/${crate}/src/${f.replaceAll("\\", "/")}`] = readFileSync(
          join(src, f),
          "utf8",
        );
  }
  return out;
}

/**
 * `usersOf(file)`: the server files that name a module (`location::…`, or in a `use`), directly or
 * through what a `lib.rs` exports of it. Null when it can't tell or when they are many.
 */
export function moduleUsers(sources) {
  const uses = new Map(); // the text of each file, without what only declares modules
  const texts = () => {
    if (uses.size === 0)
      for (const [f, t] of Object.entries(sources())) uses.set(f, declarations(t).rest);
    return uses;
  };
  return (file) => {
    const name = file.match(/^server\/crates\/[\w-]+\/src\/(?:.+\/)?(\w+)(?:\/mod)?\.rs$/)?.[1];
    if (!name || ["lib", "main", "mod"].includes(name)) return null;
    const module = name;
    const named = new RegExp(`\\b${module}::|\\buse\\s[^;]*\\b${module}\\b[^;]*;`);
    const users = new Set();
    for (const [f, text] of texts()) {
      if (f === file || !named.test(text)) continue;
      if (!f.endsWith("/lib.rs")) {
        users.add(f);
        continue;
      }
      // `pub use location::{A, B};`: those who name A or B. Anything else in a lib.rs is for all.
      const exported = new RegExp(`^pub use (?:\\w+::)*${module}::(\\{[^}]*\\}|\\w+);`, "gm");
      const names = [...text.matchAll(exported)].flatMap((m) => m[1].match(/\w+/g) ?? []);
      if (named.test(text.replace(exported, "")) || names.length === 0) return null;
      const any = new RegExp(`\\b(?:${names.join("|")})\\b`);
      for (const [g, t] of texts()) if (g !== file && g !== f && any.test(t)) users.add(g);
    }
    return users.size === 0 || users.size > MANY ? null : [...users].sort();
  };
}
