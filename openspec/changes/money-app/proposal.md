## Why
Invoices, Subscriptions, Budget and Accounts are four apps that only make sense together: a bill is
paid from an account, a subscription is a recurring transaction, the budget is computed from
transactions. Households turn them on and off together and members move between them constantly.
The account balance is also wrong by design: it adds transactions to an opening balance, so it
drifts as soon as one movement is missing, while the bank states the real figure on every statement.

## What Changes
- One app, **Money** (`money`), replaces `invoices`, `subscriptions`, `budget` and `accounts` in the
  app registry. Its page has sections: Overview (balances, what is due, where the money went this
  month, next renewals), Accounts (with transactions), Budget, Bills and Recurring. The old URLs
  redirect. API routes stay as they are and answer 404 when Money is off.
- The household and member app lists are migrated: Money is off where all four were off. The
  "Budget requires Accounts" rule goes away.
- **Balances come from the bank.** An account's balance is the latest balance recorded for it:
  the closing balance of an imported statement (camt.053/052 `CLBD`, OFX `LEDGERBAL`) or a balance a
  member enters by hand. Transactions booked after it are shown next to it ("−X in N movements
  since") and are never added to it. The opening balance disappears from the API and the UI;
  existing accounts keep the balance they showed, as a recorded balance.
- A statement may carry only a balance (no lines). camt.052 and camt.054 are read too.
- **Accounts live in a space**: Family (everyone) or a member's own. Transactions, balances, budget
  spending and subscription suggestions only count accounts the viewer sees.
- Recurring charges get a Money category (`category_id`), the same as transactions and the budget.

## Non-goals
- Statements from email, merchants, budget changes, insights and planning: later Money changes.

## Impact
- Migration `0071_money`: app lists, `accounts.owner_id`, `account_balances`,
  `subscriptions.category_id`.
- `homy-core`: `AppId::Money`, `apps::money` (tools and overview of the four parts), viewer-scoped
  accounts/transactions/budget/suggestions, statements return lines plus a stated balance and account.
- `homy-api`: balance routes; the four routers carry `AppId::Money`.
- App: `apps/money/` (manifest, sections, overview), the four pages moved under it, redirects,
  balances UI, space picker on accounts, category on subscriptions; EN/FR strings.
