# Design

## One registry on each side
- Server: `spaces::SHAREABLE` says for each kind its table, title, app and what locks it. Sharing an item
  and listing the shared ones both read it, so a new kind is listed by being shareable.
- App: `useSharedLinks` holds a `Record<LinkKind, …>` and `KINDS` a `Record<ItemKind, …>`. A new kind
  doesn't compile until it has its line in them.

## "Shared by me" means added by me
Homy doesn't record who moved an item to a space. The list has what the member added and others see. An
item someone else moved there is still the member's to take back.

## Its contents
Making an album or a folder of Documents private doesn't move what is in it, as before. Photos and
documents have rows of their own, so what stays shared stays in sight. The opposite holds for contacts,
events and what is in a folder of Files: they go with their book, calendar or folder and have no row
while it has one.

## Every space the member sees
The spaces selected in the shell don't filter this page: a space out of view must not hide a share.

## A wider link asks again
`share_links::wider` tells for every kind whether a change lets visitors see or do more. For a member
whose uploads need approval, such a change puts the link back to waiting.

## Undo
"Only me" offers Undo where going back restores the item as it was. Events, contacts and the default
calendars and books change their calendar, book or content on the way, so they don't offer it.
