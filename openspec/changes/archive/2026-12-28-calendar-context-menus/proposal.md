## Why
A right click on an event in Day or Week only offers Open and its space, and in Month, the view members
see first, it opens the browser's menu.

## What Changes
- An event's context menu also skips one occurrence and deletes the event, after asking.
- In Month, each event has that menu, and the rest of a day has its own: a new event, or that day alone.

## Impact
- Specs: `calendar`.
- Code: `apps/homy/src/apps/calendar`. No server change.
