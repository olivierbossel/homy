## Context
The four money apps share tables (`categories`, `transactions`) and depend on each other. The
assistant, Today, the calendar, contacts and the inbox check each app id separately.

## Decisions
- **One app id, four parts.** `AppId::Money` replaces the four ids. The server modules stay where
  they are (`apps::{accounts,budget,invoices,subscriptions}`) so other code and branches keep their
  paths; `apps::money` joins their tools and overview for the registry. The four routers keep their
  paths and each carries `AppId::Money`.
- **Migration of app lists.** `disabled_apps` loses the four ids; `money` is added only when all four
  were disabled (a child's default). Unknown ids were already ignored when reading, so old values do
  no harm in between.
- **Balance snapshots.** `account_balances(account_id, as_of, balance_minor, source,
  source_document_id)`, unique per account and day (a later one for the same day replaces it). The
  account's balance is the latest by `as_of`. The "since" figure is the sum and count of transactions
  with `booked_on > as_of`: a balance stated for a day already includes that day's movements. With no
  balance at all, every transaction is "since". The migration records each existing account's
  previous computed balance as of its last transaction (`source = 'opening'`), so nothing jumps.
- **Statement balance.** camt: the latest `CLBD` balance, or `CLAV` when there is none; the sign comes
  from `CdtDbtInd`. OFX: `LEDGERBAL`. CSV states no balance (bank CSVs put running balances in
  rows whose order is not reliable).
- **Privacy through the account.** Transactions have no owner of their own: a transaction is
  visible when its account is (`account_id IN (visible accounts)`). This keeps one source of truth
  and needs no sync when an account moves between spaces. Budget plans and categories stay
  household-wide; spending is computed over the viewer's accounts.
- **Client.** One route per section (`/money`, `/money/accounts`, …) all rendering the Money page,
  which picks the section from the URL; `AppManifest.sections` lets the router create them. Old
  paths redirect with their search (`?open=` keeps working).

## Risks
- Two members see different budget spending for the same month when one has private accounts.
  That is intended: a private account is private.
