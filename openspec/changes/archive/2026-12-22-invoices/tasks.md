## 1. Server
- [x] 1.1 Migration `0006_invoices.sql`
- [x] 1.2 `homy-core::qrbill` (payload parser, image decoding)
- [x] 1.3 `homy-core::invoices` (CRUD, pay/reopen, summary)
- [x] 1.4 Inbox: QR-first processing, `invoice` target, auto-file on QR
- [x] 1.5 Routes

## 2. App
- [x] 2.1 Hooks; Invoices module; inbox "File as invoice"; Today "To pay"

## 3. Tests
- [x] 3.1 QR payload parsing, QR image decode round-trip, invoice CRUD/pay/summary, inbox invoice filing
