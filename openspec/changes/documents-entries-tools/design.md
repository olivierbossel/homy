## Context
`documents::entries` already builds suggestions and creates entries through each app's own create
function (`create`), and dismisses them (`dismiss`). The tools reuse those functions. They don't
write their own SQL for the entries.

## Decisions
- **Corrections, not a full entry.** `add_document_entry` asks the server for the current
  suggestion of the target, then applies the fields the assistant gives:
  - Amounts are in major units and converted with the entry's currency.
  - An event's time zone is the member's (`ToolCtx.tz`).
  - The model never builds an entry from scratch, so ids and matches stay the server's.
- **Accounts by name.** For a new expense, the account is given by name (case-insensitive) and
  must be a non-archived account the member can see (`Viewer::sql("owner_id")`). Otherwise the
  call fails, and the model can ask the member.
- **Write tools.** `add_document_entry` and `dismiss_document_entry` are in `WRITES`. Read-only
  members and child profiles don't get them, as with the other write tools.
- **Links.** `item_links` maps the result to the bill or event made, then to the document.
  Expenses and subscriptions have no chip kind yet, so only the document is linked for them.
