# External apps: apps in packages, run in a sealed frame

## Why
Every app of Homy is compiled into it. Someone who wants a small app of their own has to change Homy itself. Letting
others write apps needs a second kind: their code can't be trusted with a family's data as Homy's own can.
This builds that kind, with packages made by Homy only. Opening it to others is a later decision.

## What Changes
- **External apps**: packages (a manifest and web files) that come with Homy, which the household owner installs.
- Their screens run in a sealed frame, without network access or the member's session.
- They reach Homy only through an SDK and a small versioned API, within permissions the owner grants and each member
  allows for their own data.
- Each app has its own storage of records, which follow spaces, quotas and exports.
- An app can describe tools for the assistant; Homy runs them on the app's own records.
- An example app, Meter readings, and documentation for developers.

## Non-goals
- Packages from anyone else: no upload, signatures, marketplace or payments.
- Code of an app on the server or in the background, and apps that call outside services.
- Access to Money, Documents, Photos, Files, the Inbox or mail.
- Moving the built-in apps: they stay compiled in.

## Impact
- Specs: new `external-apps`; `apps`, `portability`, `assistant`.
- Server: `homy-core/src/external/`, `/api/ext/v1`, the frame's files, `AuthVia::App`, tables for installations and records.
- App: the frame and its bridge, consent, Household settings → Apps, navigation; a content policy for the web and Tauri.
- New `packages/app-sdk` and `examples/meter-readings`.
- Built in phases. The first is a trial of the frame on every platform, which can change this design.
