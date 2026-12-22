## Settings
The settings are columns on `household_members` (`digest`, `digest_hour`, `digest_weekday` ISO
1–7, `digest_last_on`): a digest belongs to a membership, because a member of two households
gets one per household. The time zone and language come from the member's preferences, else
from their linked chat. When a member turns a digest on after today's hour has passed,
`digest_last_on` is set to today, so the first one comes at the next slot, not right away.

## Scheduling
`digests::run_due(now)` lists memberships whose digest is on and whose channels are allowed.
Each is due when its local time is at or after the hour, its last digest was before today, and
(for weekly) today is the right weekday. `UPDATE … SET digest_last_on = <today> WHERE
digest_last_on IS NULL OR digest_last_on < <today> RETURNING` claims a digest before it is
sent, so concurrent servers never double-send. A failed send is logged and not retried: a late
digest is worth less than a missing one. `homy-api` runs it every 5 minutes.

## Content
`digests::build` uses an internal `AuthContext` for the member (apps, profile, visibility) and
the existing services: `calendar::range` (bills are left out of it, because the Bills section
lists them), `invoices::summary`, `chores::board`, the Inbox count, `shopping::open_count` and
`photos::on_this_day`. Text uses the light markdown the channels already render (`**bold**`,
`- ` lists), in EN or FR. Expired guests and members whose channels are off get nothing.
