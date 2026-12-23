## 1. Server
- [x] 1.1 Migration `0071_money`: app lists, `accounts.owner_id`, `account_balances` seeded from the
  previous balance, `subscriptions.category_id`
- [x] 1.2 `AppId::Money` in the registry, `apps::money` joining tools and overview; every app id
  check updated (inbox, digests, calendar, contacts, members, activity, mailboxes)
- [x] 1.3 Statements: `Statement { lines, balance, account }`, camt.052/053/054, OFX `LEDGERBAL`
- [x] 1.4 Accounts: balances from snapshots, "since" figures, balance routes, import records the
  statement balance, opening balance removed from the API
- [x] 1.5 Spaces: accounts in a space; transactions, budget and subscription suggestions scoped to
  the viewer's accounts; member removal deletes their own accounts
- [x] 1.6 Subscriptions `category_id`; `pnpm gen:api`

## 2. App
- [x] 2.1 `apps/money`: manifest with sections, header with section links, overview; redirects from
  the old paths; links updated
- [x] 2.2 Accounts: balance, as of, since; space picker; balances list and entry; import message
- [x] 2.3 Recurring: category select; EN/FR strings

## 3. Tests
- [x] 3.1 Unit tests: statement balances, app sets
- [x] 3.2 Integration: statement balance is the truth, manual balances, private accounts, app ids
- [x] 3.3 e2e: accounts, budget, bills, members, guests and auth specs follow Money
