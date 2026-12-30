import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { pretend } from "./pretend.js";

// What the SDK finds in its frame: a parent, a document, and messages.
const frame = new EventTarget();
const parent = {};
const style = { setProperty: (name, value) => (style[name] = value) };
const root = { style };
Object.assign(globalThis, {
  parent,
  document: { documentElement: root },
  addEventListener: frame.addEventListener.bind(frame),
  removeEventListener: frame.removeEventListener.bind(frame),
});

const host = pretend({
  permissions: ["todo:read", "todo:write"],
  language: "fr",
  colors: { primary: "red" },
  records: { readings: [{ value: 2 }, { value: 9 }] },
  data: { todo: { lists: [{ id: "house", name: "House" }] } },
});
let homy;
let talk;

const say = (source, data, ports = []) =>
  frame.dispatchEvent(Object.assign(new Event("message"), { source, data, ports }));

before(async () => {
  homy = await import("./homy.js");
  // A message from elsewhere than Homy's page is not Homy.
  say({}, { homy: 1, context: { language: "xx", colors: {} } }, [new MessageChannel().port1]);
  talk = host.talk({ postMessage: (data, _, ports) => say(parent, data, ports) });
});
after(() => talk.port.close());

test("starts with Homy's language, colors and what is allowed", async () => {
  const home = await homy.ready;
  assert.equal(home.language, "fr");
  assert.equal(root.lang, "fr");
  assert.equal(style["--primary"], "red");
  assert.deepEqual(home.permissions, ["todo:read", "todo:write"]);
});

test("keeps records, and refuses to write over a change it hasn't seen", async () => {
  const { records } = homy;
  const listed = await records.list("readings", { sort: "-value" });
  assert.deepEqual(
    listed.records.map((r) => r.data.value),
    [9, 2],
  );
  const added = await records.add("readings", { value: 12 });
  await records.update("readings", added.id, { value: 13 }, added.version);
  await assert.rejects(records.update("readings", added.id, { value: 14 }, 1), { status: 409 });
  assert.equal((await records.get("readings", added.id)).data.value, 13);
  await records.remove("readings", added.id);
  await assert.rejects(records.get("readings", added.id), { name: "HomyError", status: 404 });
});

test("reaches what is allowed only", async () => {
  const [list] = await homy.todo.lists();
  const task = await homy.todo.add({ list_id: list.id, title: "Read the meters" });
  await homy.todo.update(task.id, { done: true });
  assert.deepEqual(await homy.todo.list(list.id), [{ ...task, done: true }]);
  await assert.rejects(homy.todo.remove(task.id), { status: 403 });
  await assert.rejects(homy.calendar.list({}), { status: 403 });
});

test("hears what changed until it stops listening", async () => {
  const heard = [];
  const stop = homy.onChange((c) => heard.push(c));
  talk.changed("readings");
  await homy.todo.lists(); // Messages arrive in order: the change came first.
  stop();
  talk.changed("readings");
  await homy.todo.lists();
  assert.deepEqual(heard, ["readings"]);
});
