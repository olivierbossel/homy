## Why
Every item in a household is either the Family's or one member's. Members can't share something with
only some of the others: the parents can't keep things between themselves, and a mother and daughter
can't keep a gift list hidden from the father. Bills and subscriptions are not even private: every
member, and every member's assistant in Telegram or WhatsApp, sees all of them. Each member should
have their own assistant that sees their data and what is shared with them, nothing else. This is
structural, and it has to happen before more apps and more data depend on `owner_id NULL = Family`.

## What Changes
- **BREAKING (data model)**: new `spaces` table. Each household has one Family space, each member one
  personal space, and any number of shared spaces whose members are listed in `space_members` with an
  `edit` or `read` role.
- **BREAKING**: every item table replaces `owner_id` (NULL = Family) with `space_id NOT NULL`, and
  gets `created_by` where it was missing: files, documents, folders, events, calendars, shopping lists,
  inbox items, photos, albums, accounts, savings goals, address books, contacts, **invoices** and
  **subscriptions**. Existing rows move to the Family space or to their owner's personal space, so
  visibility does not change.
- A member sees Family, their personal space, the shared spaces they belong to, and the personal
  spaces of the children they supervise. Anything else answers 404, through the UI, the API, the
  assistant, MCP and CalDAV/CardDAV.
- "Share…" on any item: Only me, Everyone, or chosen members. Choosing members files the item in the
  shared space for exactly those people, created on first use and renamable ("Gift ideas for Dad").
- Settings → You → Spaces: list, rename, add or remove members, leave, delete an empty space.
- Child approval applies to moving into any space other than the child's own.
- Assistant: create tools take a `space` ("me", "family" or a shared space's name); new tools
  `list_spaces` and `share_item`; the system prompt names the member's spaces.
- Removing a member keeps their personal space for the owner to export or delete, instead of deleting
  its items with the member.

## Impact
- Migration 0100 (spaces, backfill, column swap, in one transaction).
- `homy-core`: `spaces` rewritten; `AuthContext` carries the visible spaces; every app, `files`,
  `storage` (layout folder names, encryption of non-Family items), approvals, members and the
  assistant switch to `space_id`.
- API: `/api/spaces` routes; items expose `space_id`; create and move inputs take a space reference
  (`mine`, `family`, or a space id). `pnpm gen:api`.
- Client: spaces hooks, the share dialog, the space badge and filter, "Share…" in every item's menus.
- Later changes build on it: `member-data-portability` (export and import of a member's data), and
  `channels-easy-setup` (simpler Telegram and WhatsApp setup).
