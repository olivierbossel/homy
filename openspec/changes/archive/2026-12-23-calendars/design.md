## Storage
`calendars(id, household_id, owner_id NULL, name, color, source, agent_access, is_default,
position, created_by, timestamps)`. One default calendar per space: the household's Family
default, and one per member, made on first use. A default calendar can be renamed but not
deleted. `calendar_hidden(calendar_id, user_id)` stores what a member hides.

`events.calendar_id` is required (cascade on delete). `events.owner_id` stays and always equals
the calendar's owner, so every existing visibility query keeps working; moving an event or a
calendar between spaces updates it. The UID index moves from `(household_id, uid)` to
`(calendar_id, uid)` because CalDAV clients address events within a collection.

Migration backfill: a Family default per household; a "Personal" default per (household, member)
that owns events; then `calendar_id` is set from `owner_id`.

## Colors
Eight named hues (`violet` default, `blue`, `teal`, `green`, `amber`, `orange`, `red`, `pink`).
The server stores the name; the app maps it to a hue and draws it with per-theme lightness and
chroma tokens (`--cal-bg-*`, `--cal-ink-*`), so dark mode stays legible.

## Permissions
A member sees calendars in the spaces they can see (`Viewer`) and manages those of their own
space. Family calendars are managed (created, renamed, recolored, agent access, moved, deleted)
by the owner and admins only; every member still adds and edits events in them and can hide
them. The core functions take a `manager` flag (role ≥ admin) from the route. Moving a
calendar to another space follows `spaces` rules. The range query leaves out the calendars the
member hid; `?calendars=` (comma-separated ids) narrows it further.

## Agent access
The assistant, MCP and chat channels are all "agents". Their `calendar` and overview ranges keep
only calendars with `read` or `write`; `add_event`, `update_event` and `delete_event` need
`write` on the event's calendar (and on the target calendar when moving). The member's own
read-only policy still applies first. New calendars default to `read`; default and migrated calendars get `write` so assistants keep
adding events as before.
