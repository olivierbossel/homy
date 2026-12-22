## Periods
A completion belongs to a period: the day for daily chores, the Monday of the week for weekly
ones, and a fixed date (1970-01-01) for one-off chores. `UNIQUE(chore_id, period)` makes a tick
idempotent. The client sends its local `today`, so periods follow the member's day, not the server's.
A one-off chore is archived once its tick is approved.

## Who is a parent
Parents are members with the owner or admin role: they manage chores and pocket money. A child
(child profile, member role) ticks chores (pending) and notes spending. Other adults tick chores
(approved at once) but see no pocket money: a pocket they can't see answers 404.

## Pocket money as a ledger
The balance is the sum of `pocket_entries`; nothing is stored twice. Approving a tick inserts a
`reward` entry linked to the completion. Allowances are caught up lazily when pockets are read
(`pay_due`): each payday up to today adds an `allowance` entry and moves `next_on` forward by a
week or a month. A long gap pays at most 104 times, then restarts from the next payday.

## Assistant
One read-only tool lists this period's chores and the caller's visible pockets. Paying money stays
in the app, where a parent sees what they confirm.
