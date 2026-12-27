## Decisions
- **What makes two errors the same:** event, code, app, place (route, job or file) and the message
  without numbers, ids and quoted words. Line numbers are left out: they move with every change.
- **Grouped as they are written**, in the same transaction, so counts always match the entries.
- **Issues outlive logs:** 90 days after they were last seen, or as long as logs when that is longer.
- **Only errors make issues.** Warnings, such as one failed call that is tried again, don't.
- **An owner never sees an issue's own message or notes**, which can come from another household. They
  see those of the entries they may read.
- **Alerts at most once a day for an issue.** A spike is at least 20 errors in 15 minutes and 5 times
  the usual. The database marks an issue as told, so two servers don't both tell.
- **A failed alert never makes an issue.**
