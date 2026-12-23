## 1. Server
- [x] 1.1 `document_entries`, `add_document_entry` and `dismiss_document_entry` in `documents/tools.rs`; the write tools are in `WRITES`
- [x] 1.2 The member's corrections are applied over the suggestion; a new expense only goes on an account the member sees
- [x] 1.3 `assistant::item_links` for the new results

## 2. Tests
- [x] 2.1 `assistant.rs`: tool counts (22, of which 15 are read-only) and the links from an entry result
- [x] 2.2 `documents_entries.rs`: the assistant adds an expense on the family's account, and is refused a member's private account
