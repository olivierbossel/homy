# Added apps

Homy's own apps are part of it. An *added app* is a small one beside them: web files that run in a
sealed frame, as if a stranger had written them. For now only the apps that come with Homy can be
added; the format below is a preview and may still change. **Meter readings** is the first one.

## What an added app can do

The household's owner adds an app in Household settings → Apps, after reading what it asks for, and
chooses who has it. Each adult then answers for their own data, and can change the answer in the app's
Options; the owner answers for a child.

- The app keeps records of its own, in the member's space unless they share one.
- With permission, it reads, changes or deletes what the member can in the calendar, to-do lists,
  contacts and shopping lists. Each of the three is asked for on its own.
- It can't reach the internet, Homy's page, another app's records, or the member's session. It gets no
  email address, can't invite guests to an event, and can't give a task to somebody.
- A link opens outside Homy after the member has seen the whole address and agreed.
- Turned off, it disappears and its data is kept. Removed, its records are deleted for everybody.
- An export holds its records. Imported where the app isn't, they wait until the owner adds it.

One thing isn't closed yet in Safari, on the Mac and on the iPhone: a page can make the browser contact
an outside address in advance, whose name could carry a few words. It is why apps from elsewhere can't
be added yet.

## Write an added app

An app is a folder in `apps/external/<publisher>.<name>/`, with a line in
`server/crates/homy-core/src/external/packages.rs`. `homy-app.json` describes it:

```json
{
  "manifest": 1,
  "id": "homy.meters",
  "version": "1.0.0",
  "sdk": 1,
  "name": { "en": "Meter readings", "fr": "Relevés de compteurs" },
  "description": { "en": "Electricity, water and heating" },
  "icon": "gauge",
  "page": "index.html",
  "today": "today.html",
  "permissions": ["todo:read", "todo:write"],
  "collections": {
    "readings": { "fields": { "value": { "type": "number", "required": true } } }
  },
  "tools": [
    { "name": "list_readings", "does": "list", "collection": "readings", "description": "What the meters showed." }
  ]
}
```

- **`today`** is optional: a smaller page, shown as a card on Today and loaded once it is on screen. It is only read: the keyboard
  passes over it, so put nothing to press in it. Its height is three rows.
- **Fields** are `text`, `number`, `boolean`, `date`, `datetime`, `money` or `texts`. The server refuses
  anything else, a record over 64 KB, and more than 20 MB for the app in a household.
- **Permissions** are `calendar`, `todo`, `contacts` or `shopping`, with `:read`, `:write` or `:delete`.
- **Tools** let the assistant `list`, `add` or `update` records. Homy runs them; no code of the app does.

The page loads its script from a file, never from the page itself, and imports the SDK, which the server
puts beside it:

```js
import { HomyError, onChange, ready, records, todo } from "./homy.js";

const { language, permissions } = await ready;
const { records: readings } = await records.list("readings", { sort: "-value" });
await records.add("readings", { value: 4711 });

onChange((collection) => console.log(`${collection} changed`));

try {
  const lists = await todo.lists();
} catch (e) {
  // 403: not allowed by this member. 404: they don't have Todo.
  if (!(e instanceof HomyError)) throw e;
}
```

- Homy's colors come as CSS variables (`--background`, `--foreground`, `--card`, `--primary`, `--border`…).
- Keep `<body hidden>` until the page listens, or what a member does first is lost.
- A sealed frame gets no `submit` event: use `onSubmit(form, button, f)`.
- `records.update` takes the version that was read, and fails with 409 when somebody changed it since.
- An app runs only while it is open. To remind somebody, add a task or an event.

`packages/app-sdk/pretend.js` stands in for Homy, to write and test an app without a server. What the SDK
calls is listed in the [API reference](https://homy.space/docs/api/ext/).
