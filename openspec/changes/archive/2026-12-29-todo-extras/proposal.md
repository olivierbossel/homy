# Todo: repeats, messages, calendar, files, templates and links

## Why
Todo holds what members have to do, but not what comes back every week, and it stays silent: a member learns that a
task was given to them only by opening the app. Lists can't be shown to someone without an account, and the same list
(a trip, a party) is written again each time.

## What Changes
- **Repeating tasks**: every so many days, weeks, months or years, from the due date or from the day they are done.
- **Reminders and messages** in the member's Telegram and WhatsApp chats: tasks due, given to them, or commented on.
- **Tasks in the calendar**, on their day, beside bills and birthdays; the member can hide them.
- **Files and photos** on a task.
- **Templates**: save a list as a template, start a list from it.
- **Public links** to a list, with the rules of every other link in Homy.

## Impact
- Specs: `todo`, `calendar`.
- Server: `apps/todo/{repeat,notices,attachments,shares}.rs`, `routes/apps/todo.rs`, migration 0190, the calendar's
  range, files (who may read one, moving with its list, storage folders), exports, `share_mail.rs`.
- App: `apps/homy/src/apps/todo/`, the calendar page, the Share window and the Shared page, the route `/t/{token}`.
