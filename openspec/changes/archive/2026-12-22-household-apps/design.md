## Context
Modules were added one by one and reference each other directly (calendar shows bill due dates and
birthdays, inbox files money documents as bills, the assistant knows every module). Turning apps off
needs one place that knows which apps exist and one cheap check per request.

## Decisions
- **Registry over plugins.** `AppId` is a closed enum with `requires()`; no dynamic loading. Per-app
  folders give the seams without new crates or packages.
- **Store what is off.** `households.disabled_apps TEXT[]` so apps added later start enabled for
  existing households. `apps_setup_done` drives the one-time picker; existing households are marked
  done by the migration.
- **Gate in the extractor.** App routers carry their `AppId` as a request extension; the `Auth`
  extractor, which already loads the member's household, also loads `disabled_apps` and answers 404
  for a disabled app. No handler changes and no extra query.
- **Hidden, not deleted.** Data stays; re-enabling restores it. Document rows remain core file
  storage because bills link to them; with Documents off they are simply not listed.
- **Hard vs soft dependencies.** Budget computes spending from Accounts transactions, so the server
  rejects Budget without Accounts and the client toggles them together. Everything else degrades:
  calendar feeds, contact activity, inbox routing and the assistant overview skip disabled apps.
- **Owner only.** Only the owner changes apps; admins and members see a read-only list.

## Risks
- Large file moves make history harder to follow: moves are kept as moves (`git mv`) with re-exports
  so call sites change little.
