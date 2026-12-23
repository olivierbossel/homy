## 1. Server
- [x] 1.1 Migration `0080_address_books`: books, hidden, contacts.address_book_id/owner_id, new fields, JSONB lists, photos, backfill
- [x] 1.2 `contacts::books`: list, get, create, update (rename, color, agent access, space, hidden), delete, defaults
- [x] 1.3 Contacts: new fields, visibility by Viewer, writable book checks, member link, birthdays and activity per viewer
- [x] 1.4 vCard: every field, labels, photos, 3.0 and 4.0
- [x] 1.5 Photos: upload (square, 512 px JPEG), serve with ETag, delete
- [x] 1.6 Duplicates, merge, copy, move, single vCard
- [x] 1.7 Agent access in tools: `address_books`, `search_contacts`, `contact_details`, `add_contact`, `update_contact`
- [x] 1.8 Routes, Photos people visibility, member removal, `pnpm gen:api`

## 2. App
- [x] 2.1 Core hooks, field labels and EN/FR strings
- [x] 2.2 Address book list (show/hide, settings, context menu), new-book dialog
- [x] 2.3 Contact card (photo, quick actions) and full editor (labeled rows, photo, member link)
- [x] 2.4 Duplicates and merge, copy/move, share (.vcf, QR code), context menus

## 3. Tests
- [x] 3.1 Unit tests: vCard samples (Apple, Google, Outlook), photo resize
- [x] 3.2 Integration tests: backfill, books per space, 403/400, hidden, agent access over MCP, merge, copy/move, birthdays
- [x] 3.3 e2e `contacts.spec.ts` + `contacts-books.spec.ts`
