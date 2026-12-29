## Decisions
- **A table of its own, not `file_shares`.** A file link has one item with a path in Files; this one has several books, no path, and options of its own (notes). It keeps the same rules: a hashed and sealed token, a grant after the password, the creator's eyes, a guardian's approval.
- **A link is live.** It shows the books as they are now, so a list never has to be sent again. A book leaves the link when it is deleted or its creator can't see it any more; the link ends with its last book.
- **What visitors get.** The fields that describe a person. Never groups, favorites or the linked member, which are the household's own; notes only when the creator says so, since they are often private. The same filter applies to the page and to the `.vcf` file.
- **While locked, a link says nothing**, not even the names of its books.
- **Guests can't make links**: they are visitors in the household themselves.
- **Existing calendars and books keep their agent access.** Raising it could undo someone's choice, and nothing tells a chosen "read" from the former default.
