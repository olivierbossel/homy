## Why
The same company shows up as "ASSURA-BASIS SA" on a bill, "ASSURA BASIS AG PRIMES" on the bank line
and "Assura" on a document. Without one record per company, a member can't see what a company costs,
bills stay open after they are paid, and documents can't be sorted by what they are about.

## What Changes
- New `merchants` table. Transactions, bills, subscriptions and read documents are linked to a
  merchant by a normalised name (legal forms, numbers and web noise dropped; "assura" and "assura
  basis" are the same company). A well-known Swiss company comes with its category.
- A merchant's category goes to its transactions without one (or sorted by the AI), as
  `categorized_by = 'merchant'`.
- Paid-bill matching: a payment settles an open bill when the bill's QR reference is in the bank
  line, or when it is the same company and amount within 10 days of the bill's dates. One payment
  settles one bill; the bill records the payment and `paid_by = 'auto'`. Reopening it undoes the
  match for good. A bill marked paid by hand gets `paid_by = 'member'`.
- A document read with an issuer is linked to its company and tagged with the company's category
  (or the category its payments usually have), unless a member chose its tags.
- Companies section in Money: list (most spent first), and per company the last 12 months, payments,
  bills, recurring charges and documents; rename, set the category, merge into another (its names
  become aliases).
- Migration `0073_merchants`, and a one-off `merchants.link` job per household for existing data.

## Impact
- Server: `apps/money/merchants.rs` (new), accounts/invoices/subscriptions/inbox writes, documents
  index hook, `/merchants` routes, worker.
- Client: Companies section, bills show "payment found automatically", EN/FR strings.
- Specs: money.
