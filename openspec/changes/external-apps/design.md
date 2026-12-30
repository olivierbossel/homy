# Design

## Context
`household-apps` (2026-12-22) chose "registry over plugins": `AppId` is a closed list and nothing is loaded at run time.
That stays right for Homy's own apps, whose value is that they share one database. External apps are different: anyone may
have written them, and the household only has the author's word. They therefore run inside Homy, with no server of theirs.

**For now only Homy's own packages exist** (decided 2026-12-30). They are part of the server, and nothing accepts a package from
outside. The rest is built as if their code were a stranger's, so that opening later adds a door and doesn't change the walls.

## Two kinds of apps
`AppId` and `AppSet` don't change. An external app is a row in `ext_installations` (household, app id, version, manifest,
granted permissions, on or off), with a list of members it is off for. Its id is `publisher.name`: the dot keeps it
apart from the built-in ones. The app's navigation joins both lists, as `ModuleDef.id` is already a string.

*Refused:* opening `AppId` to any string. The compiler now finds every place that forgets an app, and we would lose that.

## Package and manifest
A folder with `homy-app.json` at its root, built into the server like the web app (`web.rs`). Packages from outside would be
the same folder in a zip of at most 10 MB, 30 MB and 500 files once unpacked:

```json
{
  "manifest": 1,
  "id": "example.meters",
  "version": "1.2.0",
  "sdk": 1,
  "name": { "en": "Meter readings", "fr": "Relevés de compteurs" },
  "icon": "gauge",
  "page": "index.html",
  "today": "today.html",
  "permissions": ["todo:read", "todo:write"],
  "collections": {
    "readings": {
      "fields": {
        "meter": { "type": "text", "required": true },
        "value": { "type": "number", "required": true },
        "read_on": { "type": "date", "required": true }
      }
    }
  },
  "tools": [
    { "name": "list_readings", "does": "list", "collection": "readings", "description": "Meter readings, newest first" }
  ]
}
```

- `manifest` is the format of the file and `sdk` the major version of the SDK. Homy refuses numbers it doesn't know, and unknown fields.
- English is required in names; other languages fall back to it. Icons come from a fixed list of Lucide names.
- A new version comes with a new Homy. It may add collections and optional fields. Removing or
  retyping a field, or requiring a new one, is refused: nobody could migrate the records.
- One that asks for more permissions works with the old ones until the owner accepts.
- A test checks every package against these rules, and against the version last released.

## Who allows what
1. The **owner** installs, turns off and removes. The consent screen lists the permissions in plain words.
2. **Each member** allows the app to use *their* calendar, tasks, contacts and shopping, the first time they open it.

The second step closes a hole. An app sees what the member who uses it sees, private items included, and can write records
to a shared space. With the owner's consent alone, an owner could install an app that copies their partner's private
calendar where they can read it. A member may refuse: those calls answer 403 for them and the app is told so.

Children: an app is off for them until the owner turns it on, and the owner then answers step 2, as they already see the
child's space. Guests have no external apps.

## Before packages from others
None of this is built now; each is needed before the first package from outside:
- an upload with the limits above, and an installation admin's switch, off by default: a server may host several households;
- signatures, so that an update is known to come from the same author;
- a consent screen that says what the seal can't promise (see the trial below).

## The frame
- `<iframe sandbox="allow-scripts">`. Never `allow-same-origin`, popups, forms, downloads or top navigation. The frame has an
  origin of its own: no storage, no cookies, no access to Homy's page.
- Files come from `/ext-frame/<ticket>/<path>`. A frame carries no session, so the address does: the ticket is 32 random
  bytes, kept hashed, for one installation, version and session, for 12 hours. It opens the package's files, never data.
- Each file is sent with `Referrer-Policy: no-referrer`, `nosniff`, and a policy: `sandbox allow-scripts; default-src 'none'`,
  then scripts, styles, images and fonts from this ticket's own path, `connect-src 'none'`, `form-action 'none'`,
  `base-uri 'none'`, `frame-src 'none'`. The `sandbox` in the header holds even when somebody opens the address by itself.
- `connect-src` doesn't stop a frame from navigating itself to an address that carries data. Before it shows
  the first app, Homy's page therefore adds to itself a policy that only lets frames load `<server>/ext-frame/` and `blob:`
  (`seal.ts`). A policy added this way can't be loosened, so a page sealed for another server loads again. It is the same code
  on the web and in Tauri, where the server's address is only known at run time. Previews that use `blob:` and `srcdoc`
  (`file-preview.tsx`, `sealed-page.tsx`) keep working.
- A link outside goes through `homy.openLink`: Homy shows the whole address and asks.

- `webrtc 'block'` is ignored by Chromium and WebKit, which then send packets out, so the policy leaves it out. The server therefore puts one line before every
  script of a package, which deletes `RTCPeerConnection`. No script runs without it: inline scripts, `eval` and workers are
  refused, and a frame inside the frame has another origin, whose objects are out of reach.

*Refused:* running apps in Homy's page (they would hold the session); a domain per app (a home server has one name or none).

## One door to data
The frame's page asks through a `MessagePort`, which Homy gives it once it has loaded. The port closes if the frame loads
anything else. Homy's page checks the shape and size of each message, then calls the server with an **app token**:

- prefix `hox_`, 10 minutes, for one member, session, household and installation, renewed by Homy's page;
- never given to the frame, and accepted by `/api/ext/v1` only;
- void as soon as the app is turned off or removed, or the member signs out.

`AuthVia::App(installation)` makes the server decide: *granted by the owner ∩ allowed by the member ∩ the member's own rights,
spaces and apps*. A mistake in the bridge can't give more than that. Calls are limited to 600 a minute per member and app.

## The API
`/api/ext/v1` is separate from Homy's internal routes, which must stay free to change. Its handlers call the services of
`homy-core`, so that every rule of spaces and roles holds, and answer types of their own.

- Permissions: `calendar`, `todo`, `contacts` and `shopping`, each with `read`, `write` and `delete`. Deleting is its own, as for agents.
- `me`: display name, language, time zone, color theme, role, the member's spaces. No email address.
- Records need no permission: they are the app's own.
- A permission for a built-in app that is off answers 404, like the app itself.
- What was published in `v1` is only added to. Until two real apps have used it, it is marked as a preview that may change.

The change `mcp-follows-platform` gives agents nearly every route. Apps don't get that: an agent acts for a member who
chose it and answers to them, an app is a stranger's code used by the whole household. Its catalog must keep
`/api/ext` closed to agents, who have the same data through the ordinary routes.

## Records
`ext_records`: household, installation, space, collection, id, `data` (JSON), version, author, dates.

- Checked against the fields of the manifest: text, number, yes/no, date, date and time, money (`amount_minor` and currency), a list of texts.
- Mine unless the member picks another space. Readers of a space can't write to it. Lists follow the selected spaces.
- 64 KB a record and 20 MB an app in a household, outside members' quotas; over it, 409 with usage and limit.
- Changing a record names the version it was read at; an older one gets 409, so that two members don't overwrite each other.
- Lists filter and sort on declared fields, by pages of at most 200.
- No files yet: they need quotas, thumbnails and scanning of their own.

*Refused:* a schema or tables per app. It would run a stranger's SQL and make every backup and upgrade depend on it.

## No code of an app when nobody looks
With no server part, nothing of an app runs while it is closed. So:

- **Tools of the assistant are described, not coded.** Each one lists, adds or updates records of one collection; Homy makes
  its input from the fields and runs it. None deletes.
- **Changes** (`homy.onChange`) only reach an open app, and say what kind of thing changed, never its content.

An app can't send a reminder by itself; it can add a task or an event, which Homy reminds about. Handlers in
WebAssembly are the way to go further, with limits on time and memory. That will be a change of its own.

Descriptions of tools are a stranger's words in the assistant's instructions. They are short (200 characters), shown
to the owner before installing, and given to the model as data from that app, as are the results. The remaining risk is that
of any text the assistant reads.

## The SDK
`packages/app-sdk` holds the client (types generated from OpenAPI, as `packages/api-client`), `homy.records`, `homy.me`,
`homy.openLink`, `homy.onChange`, and a stylesheet with Homy's tokens, light and dark. A pretend host lets an app be
written without a server. Homy draws the page's header and Options menu around the frame, passes `Escape` and its shortcuts
on, and gives the frame its focus in the Tab order.

## Removal and exports
Turning an app off keeps everything. Removing it deletes its records, after a red confirmation that gives their number and
offers an export. A `.homy` archive holds records and the app's manifest, not its code. Where the app isn't installed, an
import keeps the records aside, hidden, until the owner installs an app with that id.

## Risks
- **The frame doesn't behave the same in every webview**, or a home server on plain HTTP is blocked inside Tauri. Phase 0 tries
  it on every platform before the rest. If a platform fails, external apps aren't offered there or this design changes.
- **One channel stays open in WebKit** (Safari, macOS, iPhone): `<link rel="preconnect">` contacts an outside address, whose name
  can carry a few words. No policy stops it. The consent screen must not promise that nothing can leave.
- **Memory on phones**: a frame costs a page. Today shows at most three cards of external apps, loaded when seen.
- **An API is a promise.** Four areas only, marked as a preview until two apps have used them.

## Logs
`ext.installed`, `ext.accepted`, `ext.removed`, `ext.refused`: app id, version, codes and counts. Never the content of a record,
a message, or an error text written by an app.

## What the trial found (2026-12-30)
A hostile page tried to read Homy's page and to send something out.

| Where | Homy's page, session | Network, forms, windows, navigation | WebRTC, with the line | Preconnect |
| --- | --- | --- | --- | --- |
| Chromium | closed | closed | closed | closed |
| WebKit (Playwright) | closed | closed | closed | **open** |
| macOS webview, page on `tauri://localhost`, server on plain HTTP | closed | closed | not tried | open (a connection was seen) |
| Safari on iOS 18.5 (simulator) | closed | closed | not tried | open (a connection was seen) |
| Firefox, Android, Windows, Linux, iOS webview, through the tunnel | not tried yet | | | |

Navigation is closed by the `frame-src` of Homy's page alone: without it, `?secret=1` arrived.
