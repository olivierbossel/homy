## 1. Server
- [x] 1.1 `ItemLink` and `item_links` in `assistant.rs`; `links` on `ToolResultView`
- [x] 1.2 Ids in calendar (`ref_id`), contact details and shopping results
- [x] 1.3 Unit test for the mapping; integration test checks the shopping link

## 2. App
- [x] 2.1 `?open` (and `date`) search params on app routes
- [x] 2.2 Invoices, calendar, documents, photos, contacts and shopping open the item from `open`
- [x] 2.3 Link chips in the assistant sheet, EN/FR labels

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/assistant-links.spec.ts`): bill and event chips from a fake-model answer open the item
