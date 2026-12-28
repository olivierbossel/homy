An app is something a household can turn on or off, such as Shopping or Chores. Shopping is the smallest complete one: keep it open while you read.

## On the server

1. **The app's id.** Add it to `AppId` in `server/crates/homy-core/src/apps/mod.rs`. That enum is the registry: the catalogue, the settings and the filters follow it.
2. **The table.** Add a migration in `homy-db`. Every table has a `household_id`, and every item a `space_id`.
3. **The services** in `homy-core/src/apps/<id>/`. Each function takes the member's context and limits its queries to the household and the spaces they see.
4. **The assistant's tools** in `homy-core/src/apps/<id>/tools.rs`. List the ones that change something in `WRITES`, so they disappear for a read-only member.
5. **The routes** in `homy-api/src/routes/apps/<id>.rs`. The router carries the app's id: that is what answers 404 when the app is off.

Then run `pnpm gen:api` to update the TypeScript client.

## In the app

1. **The data hooks** in `packages/core/src/apps/<id>.ts`, with TanStack Query. No browser or Tauri code there: the linter checks it.
2. **The texts** in `packages/core/src/i18n/en.ts` and `fr.ts`.
3. **The page** in `apps/homy/src/apps/<id>/page.tsx`, with the shared `PageHeader`, panels and dialogs.
4. **The manifest** in `apps/homy/src/apps/<id>/manifest.ts`: the icon, the path, the keyboard shortcut and what can be created. Add it to `apps/homy/src/apps/index.ts`.
5. **A Today card**, if the app has something that needs attention, in `today.tsx`.

## Around it

- Example data in `dev/seed/apps/<id>.ts`.
- [Tests](/docs/tests/): the server's rules, and the main flow in a browser, with the keyboard and as a child.
- The app's page in the lists of `e2e/tests/keyboard.spec.ts`, `cursor.spec.ts`, `comfortable-ui.spec.ts` and `long-pages.spec.ts`. They check what every page has to respect.
- A context menu on every item, with the same actions as its buttons.
- A spec in `openspec/`.

## Rules for apps that meet

An app may use another one's data only when that app is on for the member. Check the app set first, and show nothing about it when it is off. An app never requires another.
