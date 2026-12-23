## 1. Server
- [x] 1.1 `statements::find_iban`, `iban_valid`; CSV statements take the IBAN from the header
- [x] 1.2 `accounts::import_statement` split from `import`
- [x] 1.3 `apps/money/bank.rs`: account by IBAN, PDF reading (text + AI), `import_pdf`, `from_email`
- [x] 1.4 Mailbox kind `bank_statements`, handler, `mailbox_messages.statements` (0072)
- [x] 1.5 Accounts import route accepts PDF

## 2. Client
- [x] 2.1 Settings → Email: kind, statement results
- [x] 2.2 Import dialog accepts PDF; EN/FR strings

## 3. Tests
- [x] 3.1 Unit: closing balance, Swiss banks, AI merge, IBANs
- [x] 3.2 Integration: camt and PDF by email, privacy, failure; PDF import by hand
- [x] 3.3 e2e: connect a bank address, statements update the account
