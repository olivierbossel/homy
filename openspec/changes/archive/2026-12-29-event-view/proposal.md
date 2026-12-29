# An event opens to be read

## Why
A click on an event opened its form. A member who only wants to know where and when had to read it
from fields, and could change it by accident.

## What Changes
- An event opens in a view: when, calendar, repetition, place, meeting, reminders, guests, notes and
  source document. **Edit** leads to the form, **Cancel** back to the view.
- Events that can't be changed have the view only, without a disabled form.
- A new or duplicated event still opens on its form.

## Impact
- Specs: calendar.
- App: `apps/calendar/event-details.tsx`, shared with the page of a link to calendars; `page.tsx`.
  No server change.
