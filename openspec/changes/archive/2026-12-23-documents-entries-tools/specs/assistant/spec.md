## ADDED Requirements

### Requirement: Entries from documents through the assistant
With Documents on, a read-only tool `document_entries` SHALL return a document's suggested entries
and the entries made from it. A write tool `add_document_entry` SHALL add one suggested entry. Its
title, amount, date, time and location MAY be corrected first. For a receipt, it SHALL either
attach the receipt to its matching transaction or add a new expense on an account named by the
member. A write tool `dismiss_document_entry` SHALL dismiss a suggestion. The tools SHALL:
- only reach documents the member can see
- fail when the entry's app is off
- put a new expense only on an account the member can see
Their results SHALL link the bill or event made and the document.

#### Scenario: A receipt sent by chat becomes an expense
- **WHEN** a member asks the assistant to add a receipt as an expense on the family's account
- **THEN** `add_document_entry` adds the expense on that account, linked to the receipt

#### Scenario: Someone else's private account
- **WHEN** the assistant names an account that is private to another member
- **THEN** `add_document_entry` fails and nothing is added

#### Scenario: Read-only member
- **WHEN** a read-only member's agent lists the MCP tools
- **THEN** `document_entries` is listed, and `add_document_entry` and `dismiss_document_entry` are not
