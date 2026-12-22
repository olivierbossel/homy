## Why

Every member of a household gets the same apps, the same assistant and no limits. A family needs
the owner to tailor each member: children don't need Invoices, the assistant should not change
things for them, and AI use costs money, so the owner wants a monthly ceiling per member.

## What Changes

- Each member gets a **policy** the owner edits: profile (adult or child), apps turned off for
  them, storage quota, AI on/off with monthly message and scan limits, chat channels allowed, and
  whether the assistant may change things for them. A child profile applies sensible defaults.
- The member's **effective apps** (household apps minus their own disabled apps) drive the route
  gate, navigation, the assistant, MCP and channels.
- **AI metering**: providers report token usage; every chat message, scan and categorization is
  recorded per member and month. Limits stop chat with a clear message and let scans fall back to
  manual review.
- **Assistant rights**: write tools are left out for read-only members; children get a simpler
  system prompt addendum.
- **Channels**: a member whose channels are turned off cannot link a chat and gets a short reply.
- **Preferences** (language, theme, time zone, default space) are stored on the server and follow
  the member across devices.
- New endpoints: member policy (owner), `/me/usage`, `/me/preferences`; `/me` returns effective
  apps, policy and preferences.
- App: a member sheet in Settings → Members for the owner, and a "My account" settings tab.

## Impact

- Migration `0016_members.sql`.
- `homy-ai`: `chat` and `extract` return usage.
- `homy-core`: `members.rs` (new), `auth.rs`, `ai.rs`, `assistant.rs`, `inbox.rs`, channels,
  app `tools.rs` (`WRITES`), documents/accounts AI calls.
- `homy-api`: households and auth routes.
- Client: `packages/core` hooks and i18n, settings routes.
