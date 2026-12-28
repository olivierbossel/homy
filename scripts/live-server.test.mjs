// `node --test scripts`
import assert from "node:assert/strict";
import { argon2Sync } from "node:crypto";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { test } from "node:test";
import { API_PORT, BOT_TOKEN } from "../dev/seed/config.ts";
import { startHttp } from "./fakes/http.mjs";
import {
  caddySite,
  hashPassword,
  LIVE_API_PORT,
  listening,
  liveEnv,
  liveSettings,
} from "./live-server.mjs";

const env = { HOMY_LIVE_URL: "https://homy.example.org/", HOMY_LIVE_PASSWORD: "long enough" };

test("live needs an https address and a password of its own", () => {
  assert.deepEqual(liveSettings(env), {
    url: "https://homy.example.org",
    host: "homy.example.org",
    password: "long enough",
  });
  for (const url of [undefined, "homy.example.org", "http://a.b", "https://a.b/c", "https://a.b:1"])
    assert.throws(() => liveSettings({ ...env, HOMY_LIVE_URL: url }), /HOMY_LIVE_URL/);
  for (const password of [undefined, "", "too short"])
    assert.throws(
      () => liveSettings({ ...env, HOMY_LIVE_PASSWORD: password }),
      /HOMY_LIVE_PASSWORD/,
    );
});

test("the API serves the web app and knows its address, and stays on this computer", () => {
  assert.deepEqual(liveEnv(liveSettings(env), "/web"), {
    HOMY_WEB_DIR: "/web",
    HOMY_PUBLIC_URL: "https://homy.example.org",
    HOMY_MIN_PASSWORD_LENGTH: "10",
  });
});

test("Caddy opens live's own port, never the one of `pnpm server`", () => {
  const site = caddySite("homy.example.org");
  assert.match(site, /^http:\/\/homy\.example\.org:8788 \{$/m);
  assert.match(site, /reverse_proxy 127\.0\.0\.1:8789 /);
  assert.notEqual(LIVE_API_PORT, API_PORT);
  assert.ok(!site.includes(String(API_PORT)));
});

test("only `pnpm live` starts it", () => {
  const { scripts } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  const users = Object.keys(scripts).filter((s) => scripts[s].includes("live-server.mjs"));
  assert.deepEqual(users, ["live"]);
});

test("a password is hashed the way the server reads it", () => {
  const [, kind, version, params, salt, tag] = hashPassword("long enough").split("$");
  assert.deepEqual([kind, version, params], ["argon2id", "v=19", "m=19456,t=2,p=1"]);
  const again = argon2Sync("argon2id", {
    message: "long enough",
    nonce: Buffer.from(salt, "base64"),
    memory: 19456,
    passes: 2,
    parallelism: 1,
    tagLength: 32,
  });
  assert.equal(again.toString("base64").replace(/=+$/, ""), tag);
  assert.notEqual(hashPassword("a"), hashPassword("a"));
});

const start = async (server) => {
  if (!server.listening) await once(server, "listening");
  return `http://127.0.0.1:${server.address().port}`;
};

test("a real bot reaches Telegram, the simulated one stays here", async (t) => {
  const asked = [];
  const telegram = createServer(async (req, res) => {
    let body = "";
    for await (const c of req) body += c;
    asked.push([req.method, req.url, body]);
    res.writeHead(req.url.includes("revoked") ? 401 : 200, { "content-type": "application/json" });
    res.end('{"ok":true,"result":"real"}');
  }).listen(0, "127.0.0.1");
  const api = await start(telegram);
  const options = { port: 0, imap: {}, smtp: { outbox: [] }, bridgeSecret: "s" };
  const live = startHttp({ ...options, telegram: { api, simulated: BOT_TOKEN } }).server;
  const plain = startHttp(options).server;
  t.after(() => {
    for (const s of [telegram, live, plain]) {
      s.closeAllConnections();
      s.close();
    }
  });
  const call = (base, path, body = "{}") =>
    fetch(base + path, { method: "POST", body, headers: { "content-type": "application/json" } });
  const [l, p] = [await start(live), await start(plain)];

  assert.equal((await (await call(l, "/bot1:real/getMe", '{"a":1}')).json()).result, "real");
  assert.equal((await fetch(`${l}/file/bot1:real/voice/file_1.oga`)).status, 200);
  assert.equal((await call(l, "/bot1:revoked/getMe")).status, 401);
  assert.deepEqual(asked.splice(0), [
    ["POST", "/bot1:real/getMe", '{"a":1}'],
    ["GET", "/file/bot1:real/voice/file_1.oga", ""],
    ["POST", "/bot1:revoked/getMe", "{}"],
  ]);

  // The seeded bot, and every bot of `pnpm server` and the end-to-end tests.
  assert.equal((await (await call(l, `/bot${BOT_TOKEN}/getMe`)).json()).result.id, 1);
  assert.equal((await (await call(p, "/bot1:real/getMe")).json()).result.id, 1);
  assert.deepEqual(asked, []);

  telegram.closeAllConnections();
  telegram.close();
  const down = await call(l, "/bot1:real/getMe");
  assert.equal(down.status, 502);
  assert.ok(!(await down.text()).includes("1:real"));
});

test("a port in use is seen", async (t) => {
  const s = createServer().listen(0, "127.0.0.1");
  await start(s);
  const { port } = s.address();
  t.after(() => s.close());
  assert.ok(await listening(port));
  s.close();
  await once(s, "close");
  assert.ok(!(await listening(port)));
});
