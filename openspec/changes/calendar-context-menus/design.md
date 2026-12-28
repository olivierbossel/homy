## Decisions
- **One menu per day in Month.** The day is one button, so its menu looks at what is under the pointer:
  an event, or the day. Nested menus would both open on a long press.
- **The keyboard opens the day's menu** in Month; its events are in the day's own list, with theirs.
- **Only what the member may do.** Skip and Delete are left out for invitations, read-only calendars and
  dates of other apps, as in the event's drawer.
- **The same question before deleting** as in the drawer (`DeleteEventDialog`).
- **Free time in Day and Week has no menu**: a click there already adds an event.
