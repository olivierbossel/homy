## Why
⌘K only opens a module, a settings home, or Ask Homy. Going to a part of an app, adding something, or doing what the
page offers still means finding the right button on the right page.

## What Changes
- ⌘P opens the palette as ⌘K does (Ctrl on Windows and Linux). On a phone a search button in the header does.
- It goes to every app, section and settings page the member has; does what the page on screen offers; adds an event, a
  contact, a bill, an album… from anywhere; switches space or household; reports a problem, lists the shortcuts and signs out.
- Names match whatever their accents, by place ("money budget") or another word ("dark theme"). What the member
  uses moves up; only ids and counts are kept, on the device.
- Ask Homy is always there: last, or first for a question and from the Ask bar.

## Non-goals
- Searching inside apps and adding in one line: the next two changes.

## Impact
- Specs: `app-shell`.
- Code: `packages/core/src/palette.ts`, `components/shell/palette/`, app manifests (`create`), `useOpenParam` (words that
  do something), `PageHeader` (publishes its actions). No server change.
- In a browser ⌘P no longer prints while Homy has focus; the browser's menu still does.
