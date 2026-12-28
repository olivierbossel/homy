## Why
A right click on the free time of Day and Week opened the browser's own menu, and the menus of days and
events offered little: no choice of calendar, no way to take an event to another day.

## What Changes
- Free time, days and day headings open one menu: a new event in each calendar, by space, an all-day event,
  the day or the week, and which calendars show.
- Events can be joined, found on a map, duplicated, copied and pasted, and moved to another calendar.
- The event's panel and the page's options offer the same without a right click.

## Impact
- Specs: `calendar`.
- Code: `apps/calendar`, `components/item-menu.tsx`, `packages/core/src/apps/calendar.ts`; occurrences carry
  `meeting_url` and `detached`.
