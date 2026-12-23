## Why
Money shows where the money went, but not where the household wants it to go or what it adds up
to:
- savings for a trip or a car live in someone's head;
- who paid the groceries for whom is kept in a chat;
- nobody knows what the household is worth this month against last year;
- every spring, members dig through statements for the payments their tax return asks about.

## What Changes
- **Savings goals:** a target amount, with or without a date, in the Family space or a member's
  own. A goal linked to an account follows its latest stated balance; one without an account
  follows what members enter. Money shows the progress and the amount needed each month.
- **Shared expenses:**
  - a member records what someone paid for others, split equally or by exact shares;
  - it can come from a bank transaction, through the transaction's "Split with the household"
    action;
  - Money keeps each member's balance per currency and lists the fewest payments that settle it.
  - A settlement records a payment between two members. Members record their own; the owner and
    admins record anyone's.
- **Net worth:** at the end of each month, from the stated balances of the accounts the member
  sees. Loans count against it, and each currency has its own line. Shown as a line chart with
  assets, debts and each account.
- **Tax-year help** for Switzerland, France, Germany, Italy, Spain, Austria, Belgium, the United
  Kingdom and the United States:
  - The household's country, plus canton or state, is set by the owner and admins.
  - Country profiles group the year's payments by category and by the words in the payee (a 3a
    deposit, a donation), with where each group goes in that country's return.
  - The report also shows the balances on December 31 and the documents behind them.
  - It exports as CSV and PDF.
  - The notice "Indicative only. Check every figure and the current rules before you file
    anything." is always on screen and in every export.

## Capabilities
### Modified Capabilities
- `money`: goals, shared expenses, net worth and the tax year.

## Impact
- **Migration 0076:** `money_goals`, `shared_expenses`, `shared_expense_shares`.
- **Server:** `apps/money/{goals,shared,networth,tax,report_pdf}.rs`, and
  `routes/apps/planning.rs` under `AppId::Money`. `scan::pdf::win_ansi` is shared with the
  report writer.
- **Client:**
  - Money sections Goals, Shared and Taxes;
  - a context menu on each transaction, with Open and "Split with the household";
  - hooks in `packages/core/src/apps/planning.ts`;
  - EN/FR strings.
