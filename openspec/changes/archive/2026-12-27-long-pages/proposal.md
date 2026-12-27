## Why
On a long page the title, the main action, search and "…" scroll away, so a member has to go back to the
top to use them. Photos, Documents, Contacts and Money are the worst.

## What Changes
- Every app page and Inbox share one page header. Once it has scrolled out of view, a slim bar stays at the
  top with back to top, where the member is, search, the main action and Options.
- In Money, Shopping and Chores, the place in the bar opens a menu of the other sections or lists.
- The tax exports of Money move into Options, like every rare action.
- "The tools follow you" becomes a rule of DESIGN.md.

## Impact
- Specs: `app-shell`.
- Code: `apps/homy/src/components/page-bar.tsx`, `components/shell/app-shell.tsx`, the header of each page.
