## 1. Server
- [x] 1.1 Migration `0050_calendars`: calendars, hidden, events.calendar_id, UID per calendar, backfill
- [x] 1.2 `calendar::calendars`: list, create, update (rename, color, agent access, space, hidden), delete, defaults
- [x] 1.3 Events take `calendar_id` (or `space` → default calendar); range filters hidden and `calendars`; ICS import into a calendar
- [x] 1.4 Agent access in tools: `calendars`, `calendar`, `add_event`, `update_event`, `delete_event`, overview
- [x] 1.5 Routes under `/calendars`, member removal, `pnpm gen:api`

## 2. App
- [x] 2.1 Core hooks, colors and EN/FR strings
- [x] 2.2 Calendar list (show/hide, context menu), new-calendar dialog, calendar settings sheet
- [x] 2.3 Calendar picker and colors in the event sheet, grid and agenda

## 3. Tests
- [x] 3.1 Integration tests: backfill, calendars per space, hidden, agent access over MCP
- [x] 3.2 e2e `calendars.spec.ts`: create Mine/Family calendars, another member's view, agent access, context menu
