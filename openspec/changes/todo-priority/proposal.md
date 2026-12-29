# Todo: a priority with a color, and the lists beside the tasks

## Why
A task was important or not: nothing told what can wait from what comes next. The lists were a row of pills that
scrolls away, without the space each is in, unlike the address books beside the contacts.

## What Changes
- A task has a **low, medium or high priority**, each in its color (green, amber, red) and always with its name. It has
  none until someone gives it one. The Important flag becomes a high priority.
- My tasks puts the high ones first; the assistant reads and sets the priority.
- On a wide window the lists are a **panel beside the tasks**, by space, each with its menu. On a narrow one they stay a
  row above them.

## Impact
- Specs: `todo`.
- Server: `apps/todo/`, migration 0191. The API's `important` becomes `priority`.
- App: `apps/homy/src/apps/todo/`, development and demo data.
