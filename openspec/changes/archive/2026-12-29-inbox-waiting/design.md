# Design

- **Nothing moves.** A request still lives in its app and can be answered there; the feed reads it.
- **Only who may answer sees it**: each source keeps its own rule (guardians for children, members who edit
  the album for visitors' photos, who added the document for its suggestions).
- **A visitor's photos are one entry per album**: a hundred photos of a wedding are one answer, and the preview
  still answers for each.
- **Old documents don't flood the Inbox**: `documents.suggested_at` is set when a document added in the last
  7 days is read and could give something, and cleared once all of it is answered.
- **Ignoring a payment is personal** (`ignored_suggestions`): each member sees other bills and accounts.
- An expense without its account can't be added in one click: the entry opens the document, whose form has it.
