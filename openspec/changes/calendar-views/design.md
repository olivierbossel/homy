## Decisions
- **The views are tabs beside the title** (`beside` of `PageHeader`), so the calendar's own header keeps the
  period and the arrows. The page bar shows the period.
- **The hours scroll in their own pane**, open on the morning. In the page they would push the header away on
  every visit. The day names and all-day items stay above the pane.
- **The free time of a day is one button.** A button per hour would be 168 Tab stops in a week. A click gives
  the half hour under the pointer; the keyboard starts at 9:00, and the form changes it.
- **An hour is 64px, 80px on touch**, so the shortest block (half an hour) is still easy to hit.
- **The layout is pure code in `packages/core`** (lanes, spans, days shown), tested without a screen.
- **The side panel has the day's list only in Month.** Day and Week show it in full already.
- **Always six weeks in a month**, so nothing below moves from one month to the next.
