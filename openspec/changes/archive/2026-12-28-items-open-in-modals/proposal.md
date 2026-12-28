## Why
The same action opened in two ways: a contact, an event or an invoice in a drawer against the right edge, a
chore, a shopping item or an album in a modal. Calendars and address books used both. The drawer is far from
what the member clicked.

## What Changes
- Items open in a modal over the content, centred on the page's column; on a phone, a sheet at the bottom.
- Drawers stay only for what is used alongside the page: the assistant, my settings opened from an app, the
  details of a photo, and on a phone More and the folders.
- The title and the buttons of a long form stay in view while it scrolls.
- In Month, a double-click on a day adds an event on it.

## Impact
- Specs: `app-shell`, `calendar`.
- Code: `components/ui/dialog.tsx`, `index.css`, and the item pages of every app. No server change.
