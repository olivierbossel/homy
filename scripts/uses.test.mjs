import assert from "node:assert/strict";
import { test } from "node:test";
import { declarations, isGenerated, moduleUsers, onlyDeclares } from "./uses.mjs";

test("only plain module declarations are set apart", () => {
  const before = "//! Core\npub mod files;\npub use files::Entry;\n";
  assert.ok(onlyDeclares(before, before.replace("pub mod files;", "pub mod files;\nmod places;")));
  assert.ok(onlyDeclares(before, before.replace("mod files;", "mod files;\npub(crate) mod x;")));
  assert.ok(!onlyDeclares(before, `${before}#[cfg(test)]\nmod x;\n`), "a condition");
  assert.ok(!onlyDeclares(before, `${before}pub use files::Other;\n`), "an export");
  assert.ok(!onlyDeclares(before, `${before}mod x { fn a() {} }\n`), "a module with its code");
  assert.ok(!onlyDeclares(before, before), "no change");
  const list = 'export * from "./apps";\n';
  assert.ok(onlyDeclares(list, `${list}export * from "./hooks/today";\n`));
  assert.ok(!onlyDeclares(list, `${list}export { a } from "./a";\n`));
  assert.deepEqual(declarations(before).found, ["pub mod files;"]);
});

test("the generated client is known by name, not the rest of its package", () => {
  assert.ok(isGenerated("packages/api-client/openapi.json"));
  assert.ok(isGenerated("packages/api-client/src/schema.d.ts"));
  assert.ok(!isGenerated("packages/api-client/src/index.ts"));
});

const core = "server/crates/homy-core/src";
const users = (files) => moduleUsers(() => files)(`${core}/location.rs`);

test("a module's users are those that name it", () => {
  const files = {
    [`${core}/lib.rs`]: "pub mod location;\npub mod files;\n",
    [`${core}/location.rs`]: "pub fn strip() {}\n",
    [`${core}/files.rs`]: "fn a() { crate::location::strip() }\n",
    [`${core}/video.rs`]: "use crate::{\n  error,\n  location,\n};\n",
    [`${core}/mail.rs`]: "let location = 1; // no module\n",
  };
  assert.deepEqual(users(files), [`${core}/files.rs`, `${core}/video.rs`]);
  // Exported by the crate: those who name what is exported.
  files[`${core}/lib.rs`] += "pub use location::{Place};\n";
  files[`${core}/mail.rs`] = "fn b(p: Place) {}\n";
  assert.deepEqual(
    users(files),
    ["files", "mail", "video"].map((f) => `${core}/${f}.rs`),
  );
  files[`${core}/lib.rs`] += "fn c() { location::strip() }\n";
  assert.equal(users(files), null, "the crate's own root uses it");
});

test("used by nobody, or by many: it can't be placed", () => {
  assert.equal(users({ [`${core}/files.rs`]: "" }), null);
  const many = Object.fromEntries(
    Array.from({ length: 9 }, (_, i) => [`${core}/f${i}.rs`, "use crate::location;"]),
  );
  assert.equal(users(many), null);
});
