## Plan of a category for a month
For a category and a month:
- **planned** = the one-month amount, or else the monthly amount, + the planned costs that fall in
  the month.
- **available** = planned + carry.
- **carry** applies only when rollover is on. It sums (planned − spent) over the months from
  `max(rollover_since, month − 12)` up to the month before. It can be negative.

A line is listed when it has a plan, a carry or spending.

Planned costs:
- **`once`** falls in its due month.
- **`yearly`** falls in the due month of every year from its first due date.
- **`spread`** splits the amount evenly over the months from `starts` to the due month. The due
  month gets the remainder.
  - `starts` is the current month when the cost is created, so saving starts now. For a yearly
    cost, it is the month after the previous due date.
  - From one year to the next, a yearly spread cost spreads over the 12 months that end at its
    due month.

## Projection
Projection is shown only for the current month, and only once spending has started:
spent × days_in_month / days_elapsed. Fixed bills make it overshoot early in the month, so the UI
shows it only when it goes more than 5% over the available amount.

## Why not store a plan per month
Storing only the exceptions (overrides and items) keeps the plan small. Changing the monthly amount
still applies to every month that has no override.
