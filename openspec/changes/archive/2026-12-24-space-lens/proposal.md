## Why
Each app picked its spaces its own way: tabs above Calendar, Documents and Photos, tabs on Money
accounts and goals, a select on the budget and net worth, and Photos' "Open on" preference. A member
who wants to see only the Family and "Parents" had to say so in every app, and scoped views
(budgets) had a separate memory of their own.

## What Changes
- One **space lens** per member and household, under the household switcher (and in the phone's
  More sheet): a checkbox per space the member sees, a **focus space**, "Show all spaces" and
  "New space…". Saved on the server, so every device, the assistant and the chat channels use it.
- Lists (merged views, Today cards, Inbox, assistant list tools) show the spaces the lens shows.
  Opening an item by id or link still works when its space is hidden. An explicit space filter
  still lists that space.
- Scoped views (budget, Money overview, net worth) show the focus space, named by a chip that
  opens the lens. New items with no space named go to the focus space when the member can add to it.
- Per-app space tabs, the budget's space select and Photos' "Open on" go away.
- `GET` / `PUT /api/spaces/view`.

## Non-goals
- Item badges (`PrivateMark`) and the "Save to" picker of forms stay.
- Totals across several spaces in scoped views: they keep showing one space.
- Calendar and address-book management lists keep every visible calendar and book (the calendar
  panel hides those of hidden spaces).
- The Files view keeps its own listing (its session can switch to `Viewer::bind_list`).
