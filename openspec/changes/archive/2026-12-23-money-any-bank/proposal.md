## Why
Statement reading was tuned with PostFinance. A household can bank anywhere: Swiss cantonal banks,
neobanks (Revolut, N26, Wise), or banks in the UK, the US or the rest of Europe. Their files differ
in ways that broke the import:
- accounts with no IBAN, or a masked card number;
- CSV exports with other column names, a separate direction column, or failed payments;
- month-first dates (`12/31/2026`) and dates with month names (`31 Dec 2026`);
- `-$12.50` or a Unicode minus in amounts;
- balance wording in other languages;
- scanned PDFs with no text layer.

## What Changes
- **Account matching:** an IBAN or any account number; a masked number by its last digits within
  the bank. A file without a number goes to the bank's only account, or the first one adds an
  account named after the bank.
- **Bank names:** from the IBAN for common Swiss and European banks, otherwise from the statement
  (AI reading) or the email sender ("UBS Switzerland", `alerts@revolut.com` → Revolut).
- **Currency:** a new account takes the statement's currency.
- **CSV:** EN/FR/DE/IT/ES/NL/PT headers, debit/credit and direction columns (`Af Bij`, `S/H`),
  rows of failed or reverted payments skipped, month-first dates detected per file.
- **Dates and amounts:** month names, `-$12.50`, Unicode minus.
- **Closing balances:** more wording (ending balance, saldo final, eindsaldo…).
- **Scans:** PDF statements that arrive by email are read with the shared document reader, so a
  scan without a text layer goes through the household's local text recognition, like in
  Documents. A PDF imported by hand only uses its text layer, because recognition takes too long
  for a request.

## Impact
- Server: `apps/money/bank.rs`, `apps/accounts/statements.rs`, `mailboxes` (passes the models
  through), worker.
- Client: the statement-monitor hint now says it works with any bank and reads scans (EN/FR).
- Specs: money.
