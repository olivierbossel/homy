## Why
Homy only helps when it is opened. A short message in the chat members already use (Telegram,
WhatsApp) with what matters today or this week (events, bills due, chores, things to review)
brings Homy to them.

## What Changes
- Each member chooses a digest for each household: off (default), daily or weekly, at an hour
  (and a weekday for weekly), in their time zone.
- The server sends due digests to the member's linked chats. A short loop checks every few
  minutes, and each digest is claimed atomically, so it is sent once even with several servers.
- The digest is built from the member's own view, without AI:
  - their calendar: today, or the next 7 days;
  - bills overdue or due soon;
  - chores left for them, and ticks waiting for a parent's OK;
  - Inbox items to review;
  - for weekly digests, items on the shopping lists;
  - for daily digests, photos from this day in earlier years.
  It covers only the apps the member has on. An empty digest is not sent.
- Settings → My account gets a Digest section: frequency, hour, weekday, a preview, and
  "Send me one now".
- Members whose chat channels are off, or who have no linked chat, can't turn digests on.

## Non-goals
- Push or e-mail notifications.
- AI-written digests.
- Reminders at a precise time before an event.

## Impact
- Migration `0022_digests.sql`; `homy-core/src/digests.rs`; `/me/digest` routes; a scheduler
  loop in `homy-api`.
- Client: digest hooks, the Settings section, EN/FR strings.
