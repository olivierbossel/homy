# Proposal

## Why

Transactions say where money went; a budget says where it should go. Families want one calm view:
how much is planned this month, how much is already spent, which categories are running ahead of
the month, and what it looked like over the last months, without spreadsheet work.

## What Changes

- **Budgets:** a standing monthly amount per expense category, in the household currency.
- **Endpoints:**
  - `GET /budget?month=YYYY-MM` returns the month, with:
    - each category's planned and spent amounts (budgeted ones, plus unbudgeted categories that
      have spending)
    - uncategorised spending
    - totals for planned, spent and income
    - the days elapsed and the days in the month
  - `PUT /budget/{category_id}` sets an amount; `DELETE /budget/{category_id}` removes it
  - `GET /budget/suggestions` returns the average monthly spending per category over the last
    3 full months
  - `GET /budget/history?months=6` returns spent and income per month
- **Rules for what counts:**
  - transfers are excluded
  - refunds (positive amounts in an expense category) reduce spending
  - only transactions in the household currency count
- **App:**
  - a Budget module with a month switcher and a headline of spent vs planned, with a pace marker
  - category meters, the unbudgeted spending with "Set budget", "Fill from last 3 months", and a
    6-month spending chart
  - a Today panel for this month

## Capabilities

### New Capabilities
- `budget`: monthly category budgets, spending vs plan, and history.

## Non-goals

- Envelope rollover between months.
- Budgets in multiple currencies.
