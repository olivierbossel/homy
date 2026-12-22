# Proposal

## Why

Knowing where the money goes needs the bank's own record. Most Swiss and European banks export
statements as CSV, OFX or ISO 20022 camt.053. Homy should take those files as they are, avoid
duplicates when periods overlap, recognise transfers between the household's own accounts, and
put each transaction in a category. Categories come from the household's own rules first and from
AI for the rest, so the budget is right without manual sorting.

## What Changes

- **Accounts:**
  - name, kind (`checking`, `savings`, `credit_card`, `cash`, `investment`, `loan`), institution,
    IBAN, currency, opening balance and date, archived flag
  - the current balance is derived from the transactions
- **Categories:**
  - per household, with a kind: `expense`, `income` or `transfer`
  - a default set is created the first time a household uses them
- **Transactions:**
  - signed `amount_minor` (negative means money out), booking date, raw description, a cleaned
    payee, category, notes
  - how the category was set: `rule`, `ai` or `user`
  - transfer pairing
  - a per-account import hash, used to skip duplicates
- **Import** (`POST /accounts/{id}/import`):
  - detects camt.053 XML, OFX and CSV
  - for CSV, also detects the delimiter, the header columns (date; amount or debit/credit;
    description) and the date and number formats
  - reports how many transactions were imported, skipped as duplicates, and categorised
- **Categorisation:**
  1. Household rules: a lower-case text found in the payee or description sets the category.
  2. Then a background AI job takes the transactions still uncategorised, in batches.
  - Re-categorising a transaction with "remember" creates a rule and applies it to the other
    uncategorised transactions that match.
- **Transfers:** after each import, opposite amounts in two different household accounts within
  3 days are paired and given the transfer category.
- **Subscriptions:** suggestions now also come from recurring outgoing transactions.
- **App:**
  - an Accounts module with account cards and balances, file import, a transaction list (filters
    for account, uncategorised and search), inline category changes with "always", and manual
    transactions
  - category management in Settings

## Capabilities

### New Capabilities
- `accounts`: accounts, categories, transactions, statement import, rules, AI categorisation and
  transfers.

### Modified Capabilities
- `subscriptions`: detection also uses transactions.

## Non-goals

- Live bank connections (open banking).
- Investment holdings and prices.
- Splitting one transaction across several categories.
