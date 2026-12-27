## Why
The gear in an app leaves the app for the Settings page. A member can't see what a setting does while
they change it, and has to find their way back.

## What Changes
- From an app, links to the member's own settings (the gear, the alert settings in Money, Connected
  accounts in Calendar) open in a drawer on the right. The app stays in full view beside it and follows
  each change.
- The Settings page stays as it is: from the menu, by its address, and in a new tab.
- Household settings stay a page: they are not one member's view of the app.

## Impact
- Specs: `apps`, `app-shell`.
- Code: `apps/homy` only (`settings-drawer.tsx`, `app-settings-link.tsx`, `user-settings.ts`).
