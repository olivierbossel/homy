# Invitations by email wait in the Inbox

## Why
An invitation sent by email stayed in the mail app: the member read it there, then added the event by hand.

## What Changes
- An address can pick up invitations (a monitor of its own, on for new addresses when Calendar is on).
- They wait in the Inbox: Accept, Maybe or Decline. Accepting adds the event to the member's calendar.
- A new time or place asks again; a cancellation offers to take the event out of the calendar.
- The organizer gets the answer when the member's connected account can send mail; otherwise Homy says it didn't.

## Impact
- Specs: inbox, mailboxes.
- Server: `inbox/invitations.rs`, `mailboxes`, `connections/mail.rs`, `calendar/ics.rs`, migration 0203.
- App: `routes/inbox/`, what an address picks up.
