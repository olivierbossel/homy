## Computed when asked
Alerts, forecast and review are computed from the transactions, bills and subscriptions the member
sees, each time they are asked. Nothing is stored about them, so they never go stale. `money_notices`
only records keys:
- a dismissed alert stays hidden;
- an alert or a review is sent to the chats once.

Keys are stable for the same fact:
- `spike:{category}:{month}`;
- `recurring:{merchant}`;
- `price:{merchant}:{transaction}`;
- `double:{transaction}`;
- `large:{transaction}`;
- `low:{account}:{day}`;
- `review:{month}`.

## Forecast
- **Start:** the stated balance plus the transactions booked after it. This is an estimate for the
  forecast only. The account's balance stays the bank's.
- **Assigning payments to an account:** a bill or a renewal goes to the account its company was
  last paid from, else to the account most payments leave (in the same currency).
- **Bills and renewals:** an open bill of a company stands for that company's renewal. An overdue
  bill counts today.
- **Regular payments:** they are grouped by company, else by payee, on one account, from the last
  three full months. A group needs two or more months, at most one payment a month, and amounts
  within 25% of each other. Its day is the median day of the month. It's skipped when it was already
  paid this month, or when a subscription or a bill covers its company.

## Notices
A 15-minute loop goes over every member with a linked chat and channels allowed, and with Money on.
- **Claim before sending:** the keys are inserted with `ON CONFLICT DO NOTHING RETURNING`, and only
  the returned ones are sent. Two servers never send the same notice twice.
- **What goes out:** alerts older than 3 days only show in the app, so the first run after turning
  it on doesn't flood the chat.
