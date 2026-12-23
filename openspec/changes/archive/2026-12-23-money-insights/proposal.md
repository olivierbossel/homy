## Why
Money shows balances and spending but doesn't say what needs attention:
- the salary that hasn't come in yet;
- the insurance bill that will empty the account;
- a subscription that went up, a card charged twice;
- a month far above the usual.

Members want to be told, in the app and in their chats, without checking every day.

## What Changes
- **Forecast:** for each account with a stated balance, the balance today (the bank's balance plus
  what was booked since), the open bills, subscription renewals and regular payments coming until
  the end of the month (the next month in its last week), the lowest point and the end balance.
  Regular payments are the ones that came in two of the last three months with a steady amount,
  such as the salary or the rent.
- **Warning balance** per account (`accounts.low_balance_minor`).
- **Alerts:**
  - unusual category spending: above 1.5× its 3-month average and at least 50 more;
  - a new monthly charge not in Recurring;
  - a recurring charge that went up;
  - the same amount to the same company twice within 3 days;
  - a large payment, at or above the member's amount (default 1000);
  - an account heading below its warning balance.

  Each alert has a stable key, and a member can dismiss it.
- **Month review:** spending against the plan and the month before, the top categories with their
  change, the largest payments.
- **Chats:** new alerts (from the last 3 days, at most 5 at a time) and, on the first days of a
  month from 9:00, the review of the month before. They go to the member's linked chats, once each.
- **Member settings** (`app_settings`): each alert kind, the large amount, alerts in chats, and the
  review in chats.
- **Assistant tools:** `money_overview`, `merchant_spending`, `forecast`.
- **UI:** Money overview gets Alerts (with a context menu and alert settings), the forecast (with a
  warning balance per account) and last month's review. Today shows the newest alerts.
- Migration `0075_money_insights`: `accounts.low_balance_minor` and `money_notices`, which records
  what each member was sent or dismissed.

## Impact
- Server: `apps/money/insights.rs`, `apps/money/tools.rs`, `routes/apps/insights.rs`, a 15-minute
  schedule in `main.rs`, accounts (warning balance).
- Client: insights hooks, Money overview and Today, EN/FR strings.
- Specs: money.
