// `node --test scripts`
import assert from "node:assert/strict";
import { test } from "node:test";
import { aiFromEnv, allowed } from "./dev.mjs";

const app = ["http://localhost:7420"];

test("the dev API answers the app and scripts on this computer only", () => {
  const host = "127.0.0.1:8781";
  assert.ok(allowed({ host, origin: "http://localhost:7420" }, app));
  assert.ok(allowed({ host }, app));
  assert.ok(!allowed({ host, origin: "https://evil.example" }, app));
  assert.ok(!allowed({ host, origin: "null" }, app));
  // A name that resolves to 127.0.0.1 is not this computer's.
  assert.ok(!allowed({ host: "evil.example:8781" }, app));
  assert.ok(!allowed({ host: "localhost.evil.example" }, app));
});

test("AI is on when its provider has what it needs", () => {
  assert.ok(!aiFromEnv({}));
  assert.ok(aiFromEnv({ ANTHROPIC_API_KEY: "k" }));
  assert.ok(!aiFromEnv({ HOMY_AI_PROVIDER: "openai", ANTHROPIC_API_KEY: "k" }));
  assert.ok(aiFromEnv({ HOMY_AI_PROVIDER: "ollama" }));
  assert.ok(!aiFromEnv({ HOMY_AI_PROVIDER: "off", ANTHROPIC_API_KEY: "k" }));
});
