## Why
Only the folders of Documents followed the member down a page. Elsewhere the panel beside the content scrolled
away with the top of the page, or was cut at the bottom of a small window.

## What Changes
- Every side panel is sticky and scrolls by itself when too tall: the Inbox list and the settings sections
  here, with one class (`side-panel`) and a rule for new pages. Address books and calendars follow in the
  changes of their own that are under way.

## Impact
- Specs: `app-shell`.
- Code: `index.css`, Inbox, Settings, Documents.
