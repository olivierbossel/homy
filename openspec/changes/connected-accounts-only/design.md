## Context
Connected accounts (`connections`) already hold the credentials of every mailbox and calendar
account. `mailboxes::create` and `providers::connect_caldav` were thin wrappers that created a
connection, kept for the older Email and Calendar forms. Migration 0090 adopted the older addresses
and accounts at startup, so every mailbox and calendar account (except `.ics` subscriptions) has a
`connection_id`.

## Decisions
- **One way in.**
  - Adding, renewing (password or sign-in again), checking and removing go through connections.
  - What belongs to the mail service and not to the account stays on the mailbox routes, now
    reached from the connection row: the monitors, the folder, pause, and the picked-up messages.
  - Monitors set when mail is first turned on still travel with the connection request.
- **Connection check covers mail.** `POST /connections/{id}/check` already queues the mailbox, so
  the mailbox's own check route goes.
- **`.ics` subscriptions are not accounts.** They keep their calendar-side delete. Accounts of a
  connection are removed by turning the connection's calendar service off.
- **Meeting providers stay in Calendar.** Zoom has no connected-account preset, and Teams is an
  option of the Microsoft sign-in, so the "Connect Zoom / Teams" items in the meeting picker keep
  using the calendar sign-in route.
- **Old links still land.** `email` maps to `connections` in `resolveSettingsSection` and
  `legacySettingsTab`.

## Risks
- Calendar's "Sign in again" now leaves the calendar sheet for Settings. That costs one more
  step, but the same account is renewed for mail and contacts as well.
