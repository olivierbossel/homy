## Why
A document can now become a bill, an expense, a subscription or an event, but only from its sheet
in the app. A member who sends a receipt or a letter to the assistant, by chat or by an agent over
MCP, can't ask it to add the entry. They have to open the app to do it.

## What Changes
- New read-only tool `document_entries`: the entries a document suggests and the entries already
  made from it.
- New write tool `add_document_entry`: adds one suggested entry. The member's corrections (title,
  amount, date, time, location) override the suggestion. For a receipt, it either attaches the
  receipt to the matching transaction, or adds a new expense on an account named by the member.
- New write tool `dismiss_document_entry`: dismisses a suggestion.
- The tools follow the same rules as the document sheet:
  - The target app must be on.
  - The document must be one the member can see.
  - A new expense goes only on an account the member can see.
- Their results link the bill or event made and the source document.

## Non-goals
Unlinking an entry from the assistant. Entries that aren't one of the document's suggestions.

## Impact
- Server:
  - `homy-core/src/apps/documents/tools.rs`: the three tools, with the two write tools in `WRITES`
  - `assistant::item_links`: links for the new results
- Tests:
  - `documents_entries.rs`: an expense can go on the family's account, not on a member's private account
  - `assistant.rs`: the tool counts and the links
