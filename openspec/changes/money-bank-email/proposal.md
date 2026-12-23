## Why
Swiss banks don't open their APIs to self-hosted apps (SIX bLink is for contracted providers), but
they email statements and movement notices, PostFinance with the document attached. Reading those
emails keeps Money up to date without typing anything, and the balance printed by the bank stays the
truth.

## What Changes
- New mailbox monitor kind `bank_statements` (Money): each attachment is read as a statement.
  camt, OFX and CSV go through the existing parsers; a PDF is read for its IBAN and closing balance
  (from its text, and with AI when it is set up, its movements too).
- The statement's IBAN picks the account among those the member sees; an unknown IBAN adds an
  account in the member's own space, named after the bank (Swiss clearing number) and the last
  four digits.
- The statement's balance is recorded as the account's balance; the PDF is kept as a `statement`
  document in the account's space when Documents is on.
- The accounts import accepts a PDF statement too.
- Each picked-up message lists what its statements did (account, balance, movements, new account).
- Migration `0072_mailbox_statements`: `mailbox_messages.statements`.

## Impact
- Server: `apps/money/bank.rs` (new), `accounts::import_statement`, `statements::{find_iban,
  iban_valid}`, `mailboxes` (kind, handler, poll gets the AI settings), accounts import route.
- Client: Settings → Email (kind, results), import dialog accepts PDF, EN/FR strings.
- Specs: mailboxes, accounts, money.
