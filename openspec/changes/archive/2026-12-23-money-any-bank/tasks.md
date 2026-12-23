## 1. Server
- [x] 1.1 Account matching by IBAN, account number, masked number or bank; currency from the statement
- [x] 1.2 Bank names from IBAN codes, the AI reading and the email sender
- [x] 1.3 CSV headers, direction and state columns, month-first and named dates, amounts
- [x] 1.4 Closing-balance wording; scanned PDFs read through the document reader in the mail job

## 2. Client
- [x] 2.1 Monitor hint (EN/FR)

## 3. Tests
- [x] 3.1 Unit: Revolut, US, UK, Dutch and Spanish CSVs; dates, amounts, balances, bank names,
      masked numbers
- [x] 3.2 Integration: a German camt and a Revolut CSV by email; PostFinance named from the sender
- [x] 3.3 e2e: bank email names the account after the sender
