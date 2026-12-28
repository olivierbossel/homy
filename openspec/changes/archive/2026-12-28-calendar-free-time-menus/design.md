## Decisions
- **Paste creates at once, without guests or repeat.** Guests would each get an invitation from one click.
  The toast takes the event back. Duplicate opens the form instead, where guests are visible before saving.
- **The copy lives in memory, tied to the session.** It holds the event's details, so nobody else signing in on
  the device can paste it, and the system clipboard never sees it.
- **Only calendars that show are offered for new events.** An event added to a hidden one would vanish.
- **A changed occurrence of a series doesn't move alone.** It belongs to its series' calendar, so the server
  marks it `detached` and the menu leaves Move out.
- **Maps open on OpenStreetMap**, only when the member asks.
