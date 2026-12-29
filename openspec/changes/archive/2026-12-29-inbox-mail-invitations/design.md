# Design

- **A monitor of its own, before the others.** It only takes messages whose calendar part asks something
  (`REQUEST` or `CANCEL`). Such a message isn't handed to the other kinds: its PDF, if any, stays in the mail.
- **One row per event and member** (`mail_invitations`), kept once answered, so that a later version can be compared
  with it. `SEQUENCE` says which one is newer: mail arrives out of order.
- **The event joins the calendar only when the member accepts**, without its guests: with them, Homy would
  take the member for the organizer and write to everyone.
- **A calendar that has the event already wins.** Google and Microsoft put invitations there themselves.
- **The reply comes from the invited address**, over the account's own SMTP server. From another address, calendar
  apps don't match it with a guest. The choice of what the assistant may do with the mail doesn't count here:
  the member is the one who answers.
- **A reply that fails doesn't undo the answer.** The member is told to answer in their mail app.
- **Left out**: a change of a single occurrence of a series. The series stays as it is.
