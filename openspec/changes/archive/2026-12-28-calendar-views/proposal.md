## Why
The calendar only has a month, where a busy day shows three lines and no hours. Its grid is heavy: a dark
line around every day, grey days outside the month and a strong frame around the selected one. On a long
page the side panel scrolls away from the days it explains.

## What Changes
- Day, Week and Month views, chosen beside the title. The device remembers the last one.
- Day and Week show the hours: events where they happen, side by side when they overlap, all-day items on
  top, and a line for now. A click on free time adds an event then; a click on a day of the week opens it.
- On a phone, or where seven columns don't fit, the week is a list of its days.
- A quieter month: one surface, hairlines between the weeks only, a soft fill on the selected day, and a
  color fill only on what lasts the whole day.
- The side panel stays in view beside the calendar.

## Impact
- Specs: `calendar`.
- Code: `apps/homy/src/apps/calendar` (`month.tsx`, `time-grid.tsx`, `occurrence.tsx` out of `page.tsx`),
  `packages/core/src/apps/calendar-layout.ts`. No server change.
