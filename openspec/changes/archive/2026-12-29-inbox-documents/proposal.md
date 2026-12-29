# The Inbox: a list to answer, with a confidence

## Why
The Inbox only held files, beside a long form that was always open. Homy filed what it was at least 90%
sure of, a limit no member could see or change, and nothing said how sure it was of the rest. Invitations
waited in the calendar.

## What Changes
- The Inbox is one list of what waits, with the answers at the right of each row. A click opens a preview
  beside the list; Edit opens the details in a window.
- Documents have a confidence from 0 to 100, lowered by what Homy didn't find.
- **BREAKING**: nothing is accepted by itself until the member chooses from which confidence. This replaces
  the Documents preference about chats. Bills follow the same rule once their amount and payee are known.
- Rejecting asks first, then deletes the file. "Dismiss" leaves the app.
- Invitations to events are in the list too.
- What Homy accepted by itself stays listed for 7 days, folded.

## Impact
- Specs: inbox.
- Server: `inbox/` (feed, settings, edits, place), `reader.rs` (score), migration 0200.
- App: `routes/inbox/`, Today. Next changes add more kinds of entries.
