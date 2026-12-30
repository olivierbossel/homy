import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { installers, updates } from "./collect-bundles.mjs";
import { feed } from "./update-feed.mjs";

const FILES = [
  "aarch64-apple-darwin.app.tar.gz",
  "x86_64-unknown-linux-gnu.AppImage",
  "aarch64-unknown-linux-gnu.AppImage",
  "x86_64-pc-windows-msvc.exe",
].map((end) => `homy-server-app-1.2.3-${end}`);
const signed = Object.fromEntries(FILES.map((f) => [f, `signature of ${f}\n`]));

test("every system finds its signed file in the release", () => {
  const made = feed("1.2.3", signed, new Date(0));
  assert.equal(made.version, "1.2.3");
  assert.deepEqual(made.platforms["windows-x86_64"], {
    signature: `signature of ${FILES[3]}`,
    url: `https://github.com/olivierbossel/homy/releases/download/v1.2.3/${FILES[3]}`,
  });
  assert.equal(Object.keys(made.platforms).length, 4);
});

test("a release without the key has no list, one that is half signed stops", () => {
  assert.equal(feed("1.2.3", {}), null);
  const { [FILES[0]]: _, ...rest } = signed;
  assert.throws(() => feed("1.2.3", rest), /not signed: .*aarch64-apple-darwin/);
});

test("signatures are collected beside the installers, once each", () => {
  const bundle = mkdtempSync(path.join(tmpdir(), "homy-bundle-"));
  const make = (kind, ...files) => {
    mkdirSync(path.join(bundle, kind));
    for (const f of files) writeFileSync(path.join(bundle, kind, f), "");
  };
  make("nsis", "Homy.exe", "Homy.exe.sig");
  make("macos", "Homy.app.tar.gz", "Homy.app.tar.gz.sig");
  make("deb", "homy.deb");
  const names = (list) => list.map((f) => path.basename(f.file)).sort();
  assert.deepEqual(names(installers(bundle)), ["Homy.exe", "homy.deb"]);
  assert.deepEqual(names(updates(bundle)), [
    "Homy.app.tar.gz",
    "Homy.app.tar.gz.sig",
    "Homy.exe.sig",
  ]);
  rmSync(bundle, { recursive: true });
});
