## Why
An event wears two colors of the same palette: its calendar's and its space's. They contradict each other (a blue
calendar in the violet space, two violet calendars in different spaces), so members can't tell what a color means.
Contacts has the same clash with address books.

## What Changes
- A calendar or address book is in exactly one space, so its color is enough: events and contacts have no space dot.
- The Calendars and Address books panels list their rows under each space's name and are the legend.
- An event's row and tooltip name its calendar; the space stays in accessible names, the item's menu and its own view.
- A default calendar or address book takes its space's color; a new one starts on the color used least.

## Impact
- Specs: `spaces`, `calendar`, `contacts`.
- Code: `apps/calendar`, `apps/contacts`, `components/spaces.tsx`, `components/color-picker.tsx`, `ensure_default` of both.
- Migration 0175 recolors default calendars outside personal spaces that are still violet. No API change.
