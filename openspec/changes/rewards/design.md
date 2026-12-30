# Design

## One table of wins
Each source keeps its own offer (`chores`, `todo_tasks`, `rewards`), and every win goes through `reward_wins`, unique on
member, source, item and occurrence (the period of a chore, the number of a streak). That is what makes double
payment impossible: undoing and doing again finds the same row. The title and the prize are copied into the win, so that
history stays when the chore is changed or deleted. A later source calls one function, `wins::win`, in its own transaction.

Money is an entry of the pocket (`pocket_entries.win_id`), so that the balance stays a sum of entries.

## Who approves
A child's win waits for a parent; an adult's doesn't. A parent who ticks a child's task approves it by that. The task
itself is completed at once: a list that waits for an approval would stop being a list. Chores keep the approval they
had, on the tick, and the Inbox shows one entry, not two.

## Undoing
A win that waits goes away with the tick. One that is won stays, as a prize may have been handed over; a parent takes it
back, and its money with it.

## Streaks
Counted from the approved ticks each time, never stored: wins due minus wins made. A tick approved late fills its gap,
and never pays twice.

## Privacy
Parents see children's pages. An adult's page is theirs alone: whoever offered them something sees that win only, to
hand it over. Rewards are left out of links, for visitors.

## Left for later
Photos as a proof, saving for a wish, events, school reports, screen time, points and a shop.
