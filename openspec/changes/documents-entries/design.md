## Context
Documents are read once into a `reading` (the reader's `Extraction`). Invoices already have
`document_id`, and the Inbox creates a bill from a QR-bill when it files one. Each target app owns
its create function and checks: `invoices::create`, `accounts::create_transaction`,
`subscriptions::create`, `calendar::create`.

## Decisions

**Suggestions are computed, not stored.** A suggestion depends on:
- the reading
- the apps that are on
- the household's settings
- the links that exist
- the transactions there are to match

All of these change, so suggestions are worked out on each request. Only dismissals are stored, in
`documents.dismissed_entries`. A suggestion of a kind that is already linked or dismissed is not
offered again. There is at most one suggestion per kind.

**One shape for a suggestion and a request.** `DocumentEntry` is a union tagged by `target`
(`bill`, `expense`, `subscription`, `event`). The server sends it pre-filled, and the app sends it
back, edited or not. Read-only parts are ignored on the way in: `exact` on a bill, `matched` on an
expense. An expense with a `transaction_id` attaches the receipt to that transaction. A transaction
that already has another receipt is refused with 409.

**Creating goes through each app's own function**, then sets `document_id` in a separate
statement. The Calendar session reworks the event structs, so event rows and structs are left as
they are, and the link is read with its own query. `Target::app()` is the one place that maps an
entry to its app. When Invoices, Accounts and Subscriptions merge into Money, only that function
changes.

**Expenses.**
- An expense is a positive amount on the document, stored as a negative transaction.
- The matching transaction: same household, no document yet, the exact opposite amount and the
  same currency, within ±3 days of the receipt's date, nearest first.
- Without a match, the suggested account is the household's first everyday account in that
  currency.
- The category is matched by name among the expense categories. The default categories are seeded
  first.
- Once Money lands, account visibility per member applies (`accounts::visible_accounts`).

**Appointments are never automatic.** The AI reads a wall-clock time without a time zone. The
member's browser sends its zone when it creates the event. The server falls back to UTC only for
API clients that send none.

**Automatic entries** run after filing, at the end of `documents::index`, as the system viewer.
The entries are made in the name of the member who added the document. A refusal (an invalid
amount, an archived account) is logged, and the entry stays a suggestion; reading never fails
because of it. The Inbox's own QR-bill filing creates the bill and its link first, so the bill is
not suggested or made twice.

**The reader only asks for what can be used.** `category`, `recurring` and `appointment` join the
schema only when their app is on and the household wants that kind of entry. This keeps the prompt
short for households that don't use those apps.

## Risks
- A wrong match attaches a receipt to the wrong transaction. A transaction takes only one receipt,
  the sheet shows what was matched before anything is attached, and an attachment can be unlinked.
- An AI amount that is too sure, with "Confident" on, makes a wrong bill. The default is Exact,
  and every entry links back to its document so it can be checked.
