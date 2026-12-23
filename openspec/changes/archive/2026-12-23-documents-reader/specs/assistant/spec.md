## ADDED Requirements

### Requirement: Reading documents
With Documents on, `search_documents` SHALL return each document's best passage and page. A
read-only `read_document` tool SHALL return a document's details and text, in parts, or one page of
it. A write tool `update_document` SHALL rename a document, replace its tags or move it to a folder
by name. Both tools SHALL only reach documents the member can see.

#### Scenario: Answering from a document
- **WHEN** a member asks what notice period their lease has
- **THEN** the assistant can search, read the lease's text and quote the passage with its page
