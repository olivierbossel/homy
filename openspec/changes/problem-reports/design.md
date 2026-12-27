## Decisions
- **A report is not a log entry.** A member's words are household content, which logs never hold. Reports
  have their own table, are left out of the logs, and leave with their household and their author's
  account. The log only says that a report was made.
- **Who and where come from the session.** The app never says which member or household it speaks for.
- **Failed requests aren't sent by the app:** the server already has them. The app only remembers their
  traces for a report. It sends what the server can't see: crashes, unhandled rejections, and errors
  thrown while handling an answer.
- **Queued on the device, 20 at most**, and sent after the next answer of the server, so there is no
  retry loop. The same error within a minute counts once. Signing out empties the queue.
- **An app error is told apart by its message and screen**, not its place in the code: built files change
  their names and lines with every version.
- **The screen is the route's pattern** (`/documents/$id`), never the address.
- **Limits:** 20 errors and 64 KB a request, 60 errors a minute and 10 reports an hour per member.
- **An error message offers "Report" only after an unexpected failure**, not after "a name is required".
- **Source maps leave the web app's folder at the end of the build**, so that no server can serve them.

## Not included
- Crashes of the native iOS and Android layer.
