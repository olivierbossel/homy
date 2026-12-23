## Why
Settings was one page of twelve tabs mixing what affects only me (language, my mailboxes, my
tokens) with what affects the whole household (members, storage, AI). The Channels tab and each
app's settings sheet mixed both. Even the owner couldn't tell what a change would reach.

## What Changes
- Two pages:
  - **Settings** (`/settings/<section>`): only what is mine. Preferences, Digest, Usage, Email,
    Messaging (linking my own chats), Phone backup, Agent & API tokens, then each app's personal
    preferences.
  - **Household settings** (`/household/<section>`): what applies to everyone. General, Members,
    Apps, Channels (the bot and number), AI, Categories, Storage, Activity, then each app's
    household settings.
- "Household settings" gets its own entry at the bottom of the sidebar, in the phone's More sheet
  and in the command palette.
- A plain member's Household settings are minimal: General (read-only, Leave household), Members
  and Categories. Any member may edit categories, so they stay.
- `AppManifest.preferences` (personal) joins `AppManifest.settings` (household). An app's gear
  opens my preferences, which link to the household's for the owner and admins. The mixed settings
  sheets in Documents, Photos and Calendar are gone.
- Old links keep working: `/settings?tab=<tab>` and `/<app>?open=settings` redirect.

## Impact
- `packages/core`: `settings.ts` (sections per page and role, old tab mapping), strings.
- App: routes and layout of both pages, the shell's menu entries, the Documents, Photos and
  Calendar gears, the links into Settings.
- No server change.
