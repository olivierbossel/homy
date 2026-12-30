// The SDK of Homy's external apps, as one file without dependencies: a package holds a copy that the
// server puts in it, `homy.js`. The app runs in a sealed frame; everything goes through Homy's page.

/** What Homy's page answered with an error: `status` is the HTTP status of the server. */
export class HomyError extends Error {
  constructor(status, message) {
    super(message);
    this.name = "HomyError";
    this.status = status;
  }
}

let port;
let next = 1;
const waiting = new Map();
const listeners = new Set();

function dress({ language, colors, dark }) {
  const root = document.documentElement;
  root.lang = language;
  root.style.colorScheme = dark ? "dark" : "light";
  for (const [name, value] of Object.entries(colors)) root.style.setProperty(`--${name}`, value);
}

/** Resolves with what the app starts from: the member, the language and what is allowed. */
export const ready = new Promise((resolve) => {
  const hear = (e) => {
    if (e.source !== parent || e.data?.homy !== 1 || !e.ports[0]) return;
    removeEventListener("message", hear);
    port = e.ports[0];
    port.onmessage = ({ data }) => {
      if (data.context) dress(data.context);
      if (data.changed) for (const f of listeners) f(data.changed);
      const call = waiting.get(data.id);
      if (!call) return;
      waiting.delete(data.id);
      if (data.error) call.reject(new HomyError(data.error.status, data.error.message));
      else call.resolve(data.result);
    };
    dress(e.data.context);
    resolve(e.data.context);
  };
  addEventListener("message", hear);
});

async function call(name, args) {
  await ready;
  return new Promise((resolve, reject) => {
    const id = next++;
    waiting.set(id, { resolve, reject });
    port.postMessage({ id, call: name, args });
  });
}

/** The app's own records. */
export const records = {
  /** `{ space, sort, field, equals, limit, offset }`, all optional: `{ records, total }`. */
  list: (collection, query = {}) => call("records.list", { collection, query }),
  get: (collection, id) => call("records.get", { collection, id }),
  /** In the member's own space, unless `space` names another. */
  add: (collection, data, space) => call("records.add", { collection, data, space }),
  /** From the `version` that was read: 409 when someone changed the record since. */
  update: (collection, id, data, version, space) =>
    call("records.update", { collection, id, data, version, space }),
  remove: (collection, id) => call("records.remove", { collection, id }),
};

/**
 * Homy's own data. Each call needs its permission (`calendar:read`…, see `permissions` of `ready`),
 * and fails with a `HomyError`: 403 without it, 404 when the member doesn't have that app.
 */
export const calendar = {
  /** The events between two days, such as `{ from: "2026-12-01", to: "2026-12-31", tz }`. */
  list: (query) => call("calendar.list", { query }),
  add: (event) => call("calendar.add", { data: event }),
  update: (id, change) => call("calendar.update", { id, data: change }),
  remove: (id) => call("calendar.remove", { id }),
};
export const todo = {
  lists: () => call("todo.lists", {}),
  /** The tasks of a list. */
  list: (list) => call("todo.list", { query: { list } }),
  /** `{ list_id, title, description, due_date, due_time }` */
  add: (task) => call("todo.add", { data: task }),
  update: (id, change) => call("todo.update", { id, data: change }),
  remove: (id) => call("todo.remove", { id }),
};
export const contacts = {
  /** All of them, or those that match `q`. */
  list: (q) => call("contacts.list", { query: q ? { q } : {} }),
  add: (contact) => call("contacts.add", { data: contact }),
  update: (id, change) => call("contacts.update", { id, data: change }),
  remove: (id) => call("contacts.remove", { id }),
};
export const shopping = {
  lists: () => call("shopping.lists", {}),
  /** The items of a list. */
  list: (list) => call("shopping.list", { query: { list } }),
  /** `text` as the member would write it: `milk, 2 kg apples`. */
  add: (list, text) => call("shopping.add", { data: { list_id: list, text } }),
  update: (id, change) => call("shopping.update", { id, data: change }),
  remove: (id) => call("shopping.remove", { id }),
};

/** Asks the member, then opens an address outside Homy. Resolves with whether they agreed. */
export const openLink = (url) => call("openLink", { url });

/** Calls `f` with the name of a collection when its records may have changed. Returns how to stop. */
export function onChange(f) {
  listeners.add(f);
  return () => listeners.delete(f);
}

/**
 * Runs `f` when the form is valid and the member presses its `button`, or Enter in a field. Use it
 * instead of the `submit` event, which a sealed frame never gets. The button is `type="button"`.
 */
export function onSubmit(form, button, f) {
  const send = () => {
    if (form.reportValidity()) f();
  };
  button.addEventListener("click", send);
  form.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || e.isComposing || e.target.tagName !== "INPUT") return;
    e.preventDefault();
    send();
  });
}

// Escape belongs to Homy: it closes what is over the page.
addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !e.defaultPrevented) port?.postMessage({ key: "Escape" });
});
