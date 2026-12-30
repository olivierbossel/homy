// A stand-in for Homy's page, to write and test an app without a server. Never put in a package.
//
//   <iframe id="app" sandbox="allow-scripts" src="index.html"></iframe>
//   pretend({ permissions: ["todo:read"] }).connect(document.querySelector("#app"));

const refuse = (status, message) => {
  throw Object.assign(new Error(message), { status });
};

/** Keeps items in memory; `seed` is what is there at first. */
export function pretend({
  permissions = [],
  language = "en",
  dark = false,
  colors = {},
  records = {},
  data = {},
} = {}) {
  let made = 0;
  const id = () => `pretend-${++made}`;
  const collections = new Map();
  const of = (name) => {
    if (!collections.has(name))
      collections.set(
        name,
        (records[name] ?? []).map((data) => ({ id: id(), version: 1, data })),
      );
    return collections.get(name);
  };
  const areas = Object.fromEntries(
    ["calendar", "todo", "contacts", "shopping"].map((a) => [
      a,
      { lists: data[a]?.lists ?? [], items: [...(data[a]?.items ?? [])] },
    ]),
  );
  const found = (all, wanted) => all.find((i) => i.id === wanted) ?? refuse(404, "not found");
  const drop = (all, wanted) => void all.splice(all.indexOf(found(all, wanted)), 1);

  /** What Homy answers to a call, as the SDK sends it. */
  function answer(call, args) {
    const [area, verb] = call.split(".");
    if (area === "records") {
      const all = of(args.collection);
      if (verb === "list") {
        const { sort = "", field, equals } = args.query ?? {};
        const by = sort.replace("-", "");
        const some = field ? all.filter((r) => String(r.data[field]) === equals) : [...all];
        const order = (a, b) => (a.data[by] < b.data[by] ? -1 : a.data[by] > b.data[by] ? 1 : 0);
        if (by) some.sort((a, b) => (sort[0] === "-" ? order(b, a) : order(a, b)));
        return { records: some, total: some.length };
      }
      if (verb === "get") return found(all, args.id);
      if (verb === "remove") return drop(all, args.id) ?? null;
      if (verb === "add") {
        all.push({ id: id(), version: 1, data: args.data });
        return all.at(-1);
      }
      const record = found(all, args.id);
      if (record.version !== args.version) refuse(409, "this record was changed since it was read");
      return Object.assign(record, { data: args.data, version: record.version + 1 });
    }
    if (call === "openLink") return true;
    const known = areas[area] ?? refuse(0, `unknown call: ${call}`);
    const needs = { lists: "read", list: "read", add: "write", update: "write", remove: "delete" };
    const permission = `${area}:${needs[verb]}`;
    if (!permissions.includes(permission)) refuse(403, `not allowed: ${permission}`);
    if (verb === "lists") return known.lists;
    if (verb === "list") {
      const { list } = args.query ?? {};
      return known.items.filter((i) => !list || i.list_id === list);
    }
    if (verb === "remove") return drop(known.items, args.id) ?? null;
    if (verb === "update") return Object.assign(found(known.items, args.id), args.data);
    known.items.push({ id: id(), ...args.data });
    return known.items.at(-1);
  }

  /** Talk to the app behind `target` (a window), as Homy does once its frame has loaded. */
  function talk(target) {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = ({ data: { id, call, args } }) => {
      if (!call) return;
      try {
        port1.postMessage({ id, result: answer(call, args) });
      } catch (e) {
        port1.postMessage({ id, error: { status: e.status ?? 0, message: e.message } });
      }
    };
    const context = { name: "Alex", language, dark, colors, permissions };
    target.postMessage({ homy: 1, context }, "*", [port2]);
    return { changed: (collection) => port1.postMessage({ changed: collection }), port: port1 };
  }

  return {
    answer,
    talk,
    connect: (frame) => frame.addEventListener("load", () => talk(frame.contentWindow)),
  };
}
