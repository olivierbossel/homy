# Design

## Formats
- **camt.053 (`BkToCstmrStmt`)**, parsed with `roxmltree`, namespace-agnostic (local names only).
  Each `Ntry` gives:
  - `Amt` and its `Ccy` attribute; `CdtDbtInd` (`DBIT` makes the amount negative)
  - `BookgDt/Dt` (or `DtTm`), falling back to `ValDt`
  - description, in order of preference: `AddtlNtryInf`, then the counterparty name (`Cdtr/Nm`
    for debits, `Dbtr/Nm` for credits), then `RmtInf/Ustrd`
  - the reference: `AcctSvcrRef`
- **OFX (SGML or XML):** scan the `<STMTTRN>` blocks and read `DTPOSTED` (YYYYMMDD…), `TRNAMT`,
  `NAME`, `MEMO` and `FITID`. Tags may be left unclosed.
- **CSV:**
  - Strip the BOM. Choose the delimiter (`;`, `,`, tab) that gives the most consistent column
    count over the first 20 lines.
  - The header is the first row containing both a date-like and an amount-like column name
    (EN/FR/DE/IT synonyms). Bank preambles above it are skipped.
  - Amounts come from either one amount column or debit and credit columns; debits become
    negative.
  - Dates accept `YYYY-MM-DD`, `DD.MM.YYYY`, `DD/MM/YYYY` and `DD-MM-YYYY`, plus two-digit
    years.
  - Numbers accept `'` and space thousands separators, and either `,` or `.` as the decimal
    separator; `money::parse_minor` handles them.
- The format is detected from the content, not the file extension.

## Duplicates
`import_hash = sha256(date | amount | normalised description | reference | n)`, where `n` counts
identical rows earlier in the same file. With `n`, two identical coffees on the same day both
import, while re-importing an overlapping statement skips both. A unique index on
`(account_id, import_hash)` enforces this with `ON CONFLICT DO NOTHING`.

## Payee
`clean_payee(description)` builds the payee:
- removes card and payment boilerplate ("Achat", "Paiement", "Kartenzahlung", "TWINT",
  "Debit card", "Carte" …), dates, times, card numbers and long digit runs
- collapses whitespace, keeps the first 60 characters, and title-cases a text written all in
  capitals

The AI may suggest a better payee during categorisation.

## Rules
- `category_rules(pattern, category_id)`. Matching is `position(pattern IN lower(payee || ' ' ||
  description)) > 0`.
- The longest pattern wins.
- Rules apply on import, and when a rule is created (to the uncategorised transactions only).

## AI categorisation
- Job `transactions.categorize` (per household) takes up to 100 uncategorised transactions in
  each batch.
- It sends their id, date, amount, payee and description, together with the list of expense and
  income category names. The schema asks back for `{id, category, payee}`. A category that does
  not exist is ignored.
- The job runs again until nothing is left or no progress is made.
- It is skipped when AI is not ready, so transactions simply stay uncategorised.

## Transfers
- A pair is one outgoing (`a < 0`) and one incoming (`b = −a`) transaction:
  - in different accounts of the same household
  - with booking dates at most 3 days apart
  - both not yet paired
- Both transactions get the same `transfer_id` and the `Transfer` category.
- Pairing is greedy, by closest date.

## Balances
`balance = opening_balance + sum(amount)` over all transactions, so the opening date is only
informative.
