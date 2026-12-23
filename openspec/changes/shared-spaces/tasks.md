## 1. Data
- [x] 1.1 Migration 0100: `spaces`, `space_members`, triggers creating Family and personal spaces, backfill for existing households and members
- [x] 1.2 Same migration: `space_id` and `created_by` on every item table, filled from `owner_id`; invoices and subscriptions in Family
- [x] 1.3 Same migration: drop `owner_id`, rebuild indexes and default-calendar/book uniques on `space_id`

## 2. Server core
- [x] 2.1 `spaces`: Viewer over space ids, Scope/SpaceFilter with shared spaces, SpaceRef, list/for/create/rename/members/leave/delete, move_item with approval
- [x] 2.2 `AuthContext` loads visible spaces; system viewer; members leaving archives the personal space
- [x] 2.3 Files and storage: placement, layout folders, encryption, quotas by space
- [x] 2.4 `/api/spaces` routes and space-aware item outputs; `pnpm gen:api`

## 3. Apps
- [x] 3.1 Shopping (reference app)
- [x] 3.2 Documents, folders, inbox, files view, approvals
- [x] 3.3 Photos and albums
- [x] 3.4 Calendar (calendars, events, DAV, feeds)
- [x] 3.5 Contacts (books, contacts, CardDAV)
- [x] 3.6 Money: accounts, goals, shared expenses, net worth, tax, merchants
- [x] 3.7 Invoices and subscriptions filtered by viewer
- [x] 3.8 Assistant: space parameter, `list_spaces`, `share_item`, system prompt

## 4. Client
- [x] 4.1 Core: spaces hooks, SpaceRef type, ownership by space, EN/FR strings
- [x] 4.2 Share dialog, space badge, filter with shared spaces, "Share…" in item menus
- [x] 4.3 Settings → You → Spaces; former members' spaces in Settings → Members

## 5. Tests
- [x] 5.1 Server: shared space visibility across apps, read role, same-set reuse, upgrade keeps visibility, member leaving
- [x] 5.2 e2e: gift list shared between mother and daughter hidden from father; move to Family and back
