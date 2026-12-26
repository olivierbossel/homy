#!/usr/bin/env node
// A stand-in for llama.cpp's `llama-server` (HOMY_LLAMA_SERVER), for tests: the options and the
// part of the API Homy uses, with answers that need no model.
//   SAY:<text>   answers <text>       SLOW   takes half a second       CRASH   exits
import { createServer } from "node:http";
import { basename, dirname } from "node:path";

const arg = (name) => process.argv[process.argv.indexOf(name) + 1];
const model = basename(dirname(arg("--model")));
const key = process.env.LLAMA_API_KEY;
const started = Date.now();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** The least that follows a schema, with something to see in the fields Homy shows. */
const KNOWN = { kind: "invoice", title: "Read on this server", caption: "Seen on this server" };
function fill(schema, name) {
  if (name in KNOWN && (!schema.enum || schema.enum.includes(KNOWN[name]))) return KNOWN[name];
  if (schema.enum) return schema.enum[0];
  if (schema.type === "object")
    return Object.fromEntries(
      Object.entries(schema.properties ?? {}).map(([k, v]) => [k, fill(v, k)]),
    );
  if (schema.type === "array") return [];
  if (schema.type === "number" || schema.type === "integer") return name === "confidence" ? 0.9 : 0;
  return schema.type === "boolean" ? false : "";
}

createServer(async (req, res) => {
  const send = (status, body) => {
    res.writeHead(status, { "content-type": "application/json" });
    res.end(JSON.stringify(body));
  };
  if (req.url === "/health")
    return Date.now() - started < 150
      ? send(503, { error: { message: "Loading model" } })
      : send(200, { status: "ok" });
  if (req.headers.authorization !== `Bearer ${key}`)
    return send(401, { error: { message: "Invalid API Key" } });
  let raw = "";
  for await (const chunk of req) raw += chunk;
  const body = JSON.parse(raw);
  const last = JSON.stringify(body.messages.at(-1).content);
  if (last.includes("CRASH")) {
    console.error("error: the test asked for a crash");
    process.exit(1);
  }
  if (last.includes("SLOW")) await wait(500);
  const schema = body.response_format?.json_schema?.schema;
  const content = schema
    ? JSON.stringify(fill(schema))
    : (last.match(/SAY:([^"\\]+)/)?.[1] ?? `Answered by ${model}`);
  send(200, {
    choices: [{ finish_reason: "stop", message: { role: "assistant", content } }],
    usage: { prompt_tokens: 12, completion_tokens: 3 },
  });
}).listen(Number(arg("--port")), arg("--host"));
