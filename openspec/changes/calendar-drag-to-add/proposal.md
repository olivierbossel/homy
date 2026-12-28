## Why
A click on free time adds a one-hour event. For any other length the member has to change the end in the
form, although the hours are right there to draw it on.

## What Changes
- In Day and Week, a drag over free time opens a new event with the start and the end it covered.
- The drag shows the event as it grows, with its times.

## Impact
- Specs: `calendar`.
- Code: `apps/homy/src/apps/calendar` (`time-grid.tsx`, `page.tsx`),
  `packages/core/src/apps/calendar-layout.ts`. No server change.
