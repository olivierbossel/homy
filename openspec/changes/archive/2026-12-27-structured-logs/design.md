## Decisions
- **In Postgres, not files.** Filters by member, household or app are queries, and self-hosters have one
  thing to run. The console keeps its lines for when the database itself is down.
- **One partition a day.** Dropping a day gives its disk space back at once; deleted rows would not, and
  the size limit would never be reached. Partitions are made by the server, not by migrations.
- **Never in the way.** Entries go through a bounded queue to one writer. A full queue drops entries and
  says how many; a database that is away is tried again.
- **The action follows the task** (`tokio::task_local`), not a tracing span: it works without a
  subscriber, reaches spawned tasks and jobs explicitly, and gives each test its own store.
- **Two ways in.** `Entry::record` for what is worth a stable name; a `tracing` layer for the rest, so
  that existing lines count.
- **Privacy.** Routes as templates, never paths (share links carry their secret there). Refusals keep
  their code, not their message, which may repeat what was typed. Tool names, never their input. A
  redaction pass is a safety net, not the rule.
- **Owners.** An entry in a space they don't see is left out. When the space isn't known and the entry is
  another member's, only its technical fields show, and searching its words finds nothing.

## Risks
- Log text may still quote a service's answer. It is redacted and kept for a limited time.
- Backups leave logs out: restoring a backup starts with empty logs.
