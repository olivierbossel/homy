# Design

## Repeating
- A task holds `every`, `unit` and what it counts from. Completing it makes the next one, with its description, person,
  files and sub-tasks (open again). The one that was completed stays in the list as what was done.
- The next day is the first one that isn't past, so that a task left for weeks doesn't come back overdue.
- Monthly and yearly repeats remember their day: 31 January, 28 February, 31 March.
- Undo removes the next one when nobody changed it. When somebody did, both stay, and only the next one repeats.

## Messages
- Homy has no push notifications: without a linked chat, a member sees these in the app only.
- Notices are written in the transaction of the change and sent by a loop every minute, which takes each one first, so
  that several servers send it once. Reminders are claimed the same way, for each task, member and time.
- What a member may see is checked when the message is sent, not when the notice was written.
- A task nobody is assigned to reminds the owner of the list when it is private, and nobody when it is shared.

## Calendar
- `GET /api/events?todo=true` adds them. Feeds, CalDAV and shared calendars never hold tasks: these leave Homy.

## Links
- `todo_shares` follows `calendar_shares` and `share_links.rs`: a link sees what its creator sees now.
- Two switches, both off: details (people, descriptions, comments, files), and completing and adding tasks.
- Templates have no links: there is nothing to do on them.
