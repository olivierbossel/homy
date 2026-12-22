## Why
Homy has grown into ten modules side by side. Households differ: some never track bank accounts,
others have no use for a shared shopping list. The platform should be a small core plus apps the
household owner chooses, so the app stays simple for each family and the code has clear seams.

## What Changes
- Split the product into a **core** (auth, households, Today, Inbox and scanning, file storage, AI,
  assistant/MCP, channels, settings) and eight **apps**: Calendar, Documents, Contacts, Shopping,
  Budget, Subscriptions, Invoices, Accounts.
- Each app lives in its own folder with a manifest, on the server (`homy-core/src/apps/<id>`,
  `homy-api/src/routes/apps/<id>.rs`) and the client (`apps/homy/src/apps/<id>`).
- The owner turns apps on or off in Settings → Apps, and picks them once when a household is
  created. Turning an app off hides it everywhere and keeps its data.
- Budget requires Accounts. Other links between apps are soft: they only show when both apps are on.

## Impact
- New migration `0015_apps.sql` (`households.disabled_apps`, `households.apps_setup_done`).
- New endpoints `PUT /api/households/current/apps`, `GET /api/apps/catalog`; disabled apps' endpoints
  answer 404.
- Assistant, MCP and chat channels only offer the tools of enabled apps.
- Code moves into per-app folders; behaviour of enabled apps is unchanged.
