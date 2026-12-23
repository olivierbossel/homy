## 1. Server
- [x] 1.1 Migration 0073: merchants, merchant_id links, paid_transaction_id/paid_by/unmatched, link job
- [x] 1.2 `merchants.rs`: keys, matching, well-known categories, link_pending, bill matching
- [x] 1.3 Hooks after transaction, bill, subscription and inbox writes; documents index hook
- [x] 1.4 `/merchants` list, detail, update, merge; worker job

## 2. Client
- [x] 2.1 Hooks, Companies section with context menus, sheet and merge dialog
- [x] 2.2 Bills show a payment found automatically; EN/FR strings

## 3. Tests
- [x] 3.1 Unit: keys, matching, well-known companies
- [x] 3.2 Integration: payees, categories, merge, paid bills (window, QR, undo, by hand), privacy,
      Money off, document category tag
- [x] 3.3 e2e: companies, category, merge by context menu, bill paid automatically, privacy
