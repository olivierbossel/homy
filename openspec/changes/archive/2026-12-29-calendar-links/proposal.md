## Why
Address books can be shared by a private link, with people who may keep them up to date. A calendar needs the same: the school parents' dates, the football season, the weeks a holiday house is taken. Today the only link is the member's own feed, which holds everything they see and can't be changed.

## What Changes
- A member makes a private link to one or several calendars. Anyone holding it sees their events by month, week or day, without an account, and may save them as an `.ics` file.
- A link may expire, ask for a password and forbid saving. Notes and meeting links stay out unless the member includes them; guests, bills and birthdays are never shown.
- An option, off by default, lets people add, change and delete events.
- Links are listed in the dialog that makes them and in Settings → Shared links. A child's link waits for a guardian.
- A link may have a name of its own, which visitors see at the top.

## Impact
- Specs: `calendar`.
- Data: tables `calendar_shares` and `calendar_share_calendars` (0186).
- API: `/api/calendar-shares` for members, `/api/k/{token}` for visitors.
- Code: `share_links.rs` (rules shared with address books), `apps/calendar/shares.rs`, `packages/core/src/apps/calendar-links.ts`, `apps/homy/src/components/{list-links,link-gate}.tsx`, `apps/homy/src/apps/calendar/{links,visitor,period,event-form}.tsx`.
