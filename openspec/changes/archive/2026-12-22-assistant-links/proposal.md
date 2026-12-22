## Why
The assistant shows which tools it used ("Bills · Calendar") but not what they found. A member who asks
"when is the Swisscom bill due?" reads the answer and then has to look for the bill again.

## What Changes
- Tool results carry `links`: the bills, events, documents, photos, contacts and shopping lists they found
  or changed (at most six per result), computed from the result when a conversation is shown.
- Calendar, contact and shopping tool results include the ids needed for this.
- The assistant sheet shows these links as chips under the answer. A chip opens the item in its app:
  the bill's sheet, the event on its day, the document, the photo in the lightbox, the contact, the list.
- App routes accept `?open=<id>` (and `&date=` for the calendar).

## Non-goals
- No links for budget, accounts or subscriptions results.
- No previews or thumbnails in chips.
- Links are not stored; old conversations get them too, and an item the member can no longer see simply
  doesn't open.

## Impact
- server: `homy-core/src/assistant.rs` (`ItemLink`, `item_links`), calendar/contacts/shopping tools.
- client: `components/shell/assistant.tsx`, app pages (invoices, calendar, documents, photos, contacts,
  shopping), router search params.
