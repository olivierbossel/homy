## Why
New items went to the whole Family unless a member chose otherwise, so sharing was the default and
privacy the choice. It should be the other way round: Mine is the normal space, and Family or any other
space is an exception the member picks on purpose.

## What Changes
- **BREAKING** A new item that names no space goes to the member's own space instead of Family, in every
  app, through the assistant, from chats and mail, and for API clients. Members who chose "New items go
  to: Family" keep it, and items already in Homy don't move.
- The household's default space for new photos is Mine instead of Family.
- A document or folder added inside a folder goes to that folder's space; an event made from a document
  goes to the document's space.
- The assistant's `add_event` and `add_contact` take a `space` instead of `private`.
- Lists no longer mark items in Mine; pickers list Mine first.
- Money's overview and budget still open on Family when nothing is chosen: that is what a household looks
  at together, not where new items go.

## Impact
- Specs: `spaces`, `assistant`, `budget`, `calendar`, `documents`, `inbox`, `invoices`, `photos`,
  `shopping`.
- Code: `homy-core/src/spaces.rs` (`default_space`, `resolve_new`) and the create functions of each app;
  `packages/core/src/spaces.ts`; pickers, forms and `SpaceMark` in `apps/homy`.
