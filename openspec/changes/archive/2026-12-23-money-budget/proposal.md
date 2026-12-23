## Why
A flat monthly amount per category doesn't fit how a household spends. December costs more than
March, the car insurance lands once a year, and money not spent on groceries this month is still
there next month. The month view also shows only a total for uncategorised spending, so a member
has to leave the budget to sort it.

## What Changes
- **One month only:** a category's amount can be set for a single month on top of its usual monthly
  amount. Clearing it brings back the monthly amount.
- **Planned costs:** one-off or yearly costs with a name, category, amount and due month. A cost is
  planned in its due month, or with `spread` it is saved for in equal parts up to that month. The
  due month takes the rounding.
- **Rollover:** each category can carry over what's left (or what was overspent) from earlier months.
  It counts from the month rollover was turned on, up to 12 months back.
- **Month view, per category:** the usual monthly amount, the one-month amount, planned costs, the
  carry, what's available, spent, last month's spending, and a projection to the end of the month.
- **Uncategorised spending:** the month view lists the transactions to sort (only on the accounts
  the member sees), and each one gets a category from the budget screen.
- Routes:
  - `PUT /budget/{category}` takes `rollover`;
  - `PUT` and `DELETE /budget/{category}/months/{YYYY-MM}`;
  - `GET` and `POST /budget/items`, and `PATCH` and `DELETE /budget/items/{id}`.
- Migration `0074_budget_plans`.

## Impact
- Server: `apps/budget/mod.rs`, `routes/apps/budget.rs`.
- Client: budget hooks, Budget section (row details, dialog, planned costs, sorting), EN/FR strings.
- Specs: budget.
