# Tasks

Each phase lands by itself and leaves Homy working. External apps stay hidden until phase 3 is done.

## 0. Trial of the frame (decides whether the rest holds)
- [x] 0.1 A page with a sealed frame, tried in Chromium, WebKit, the macOS webview and Safari on an iPhone
- [ ] 0.1b The same in Firefox, on Android and in the iPhone app; Windows and Linux in CI
- [x] 0.2 The same against a home server on plain HTTP
- [ ] 0.2b The same behind the tunnel
- [x] 0.3 What still gets out: `fetch`, images, forms, navigation, WebRTC, prefetch; written down per platform
- [ ] 0.4 Keyboard, screen reader, touch scrolling and the on-screen keyboard inside the frame
- [x] 0.5 Update `design.md` with the results. Asked: accepted, with Homy's own packages only

## 1. Install, frame and records
### Server
- [x] 1.1 Tables: installations, members' answers, tickets, records
- [x] 1.2 Packages built into the server; their manifests, checked by unit tests
- [x] 1.3 Install, accept new permissions, turn on and off, per member, remove
- [x] 1.4 `/ext-frame/<ticket>/…` with its policy; app tokens and `AuthVia::App`
- [x] 1.5 `/api/ext/v1/me` and `/records`: spaces, roles, versions, limits, pages
- [x] 1.6 Logs
### App
- [x] 1.7 A policy that Homy's page adds to itself before the first app; file and HTML previews still work
- [x] 1.8 The frame and its bridge, in `apps/homy/src/external/`
- [x] 1.9 Household settings → Apps: the list, consent, remove; each member's controls
- [x] 1.10 Navigation, palette, Today cards; strings in English and French
### Tests
- [x] 1.11 Server: each refusal of the spec, for an admin, a member, a child, a guest and another household
- [x] 1.12 End to end: install, allow, add a record, second member, turn off, remove; with the keyboard alone; on a phone
- [x] 1.13 End to end: a hostile app that tries the network, Homy's page and navigation; on the server, another app's records
- [x] 1.14 The page joins `comfortable-ui`, `long-pages`, `keyboard` and `cursor`

## 2. SDK and example
### App
- [x] 2.1 `packages/app-sdk`: client, types, styles, pretend host
- [x] 2.2 `apps/external/homy.meters`: readings by meter, a chart, a Today card
- [x] 2.3 Development data installs the example (`dev/seed`)
### Tests
- [x] 2.4 Unit tests of the SDK against the pretend host, and the same tests against Homy
- [x] 2.5 End to end: Meter readings, packaged and installed

## 3. Homy's own data
### Server
- [x] 3.1 `calendar`, `todo`, `contacts` and `shopping`: read, write, delete
- [x] 3.2 Each member's answer, and the owner's for a child
- [ ] 3.3 `/api/ext` stays closed in the agents' catalog
### App
- [x] 3.4 The member's question on first opening, and changing the answer in Settings
- [x] 3.5 Meter readings adds a task to read the meters
### Tests
- [x] 3.6 Server: every permission granted, not granted, refused by the member, and with the built-in app off
- [x] 3.7 End to end: a member refuses and the app still opens

## 4. Assistant, exports and documentation
### Server
- [x] 4.1 Described tools in the assistant, MCP and chats
- [x] 4.2 Records in `.homy` archives; records kept aside until the app is installed
### App
- [x] 4.3 Developer documentation on homy.space, and the reference of `/api/ext/v1`
### Tests
- [x] 4.4 Server: tools for a read-only member and with the app off; export, import, install afterwards
- [x] 4.5 End to end: ask the assistant for a reading, export and import
