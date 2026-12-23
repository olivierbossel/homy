## 1. Server
- [x] 1.1 Migration `0041_documents_entries`: `document_id` on transactions, subscriptions and events; `documents.dismissed_entries`
- [x] 1.2 Settings: automatic entries (off, exact, confident) and one switch per kind of entry
- [x] 1.3 Reader: receipt category, regular payment and appointment, only for apps that are on
- [x] 1.4 `documents::entries`: suggestions, links, create through each app, attach a receipt to its transaction, dismiss, unlink, source of an entry, automatic entries after indexing
- [x] 1.5 Routes and OpenAPI (`EntryTarget`, `DocumentEntry`, `EntryLink`)

## 2. App
- [x] 2.1 Hooks and strings (EN/FR)
- [x] 2.2 Entries panel in the document sheet: linked entries (open, unlink) and editable suggestions (add, dismiss)
- [x] 2.3 Household settings: automatic entries and switches
- [x] 2.4 `SourceDocumentLink` in the Calendar event sheet
- [x] 2.5 `useOpenParam` only takes `?open` on its own page

## 3. Tests
- [x] 3.1 Unit tests: bill, subscription and appointment drafts; what is created on its own
- [x] 3.2 Integration tests (`documents_entries.rs`): bill suggested then made, made on its own when confident; receipt attached to its transaction, a taken transaction refused, a new expense; subscription dismissed, unlinked, app off (409); appointment in the member's time zone; a private document's entries
- [x] 3.3 e2e (`documents-entries.spec.ts`): attach a receipt, add an edited bill, add an appointment and come back from the calendar; dismiss; household setting for admins only
