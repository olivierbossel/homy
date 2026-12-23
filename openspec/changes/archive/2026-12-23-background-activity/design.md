## Context
Jobs live in the `jobs` table (`homy-jobs`), each with a kind, a payload naming what it works on,
attempts and the last error. Handlers mark their item failed (an Inbox item, a photo, a document)
after the last attempt.

## Decisions
- **One registry of kinds** (`activity::KINDS`) maps each kind to its app. A unit test checks that
  every kind the worker handles is listed, so new jobs don't go unnoticed. Kinds of apps that are
  off are left out of every query, which matches "a turned-off app disappears".
- **Labels from payloads**, resolved in SQL for each kind: a photo's or file's name, an Inbox
  item's file name, a document's title, an import's path. An item in another member's private
  space has no label, so admins see that work happens without seeing what it is. Storage deletions
  have no label (their key is a path). The raw payload is never sent.
- **Pause** is a timestamp on the household. `claim` skips the jobs of paused households,
  including jobs whose lease expired, and running jobs finish. Resuming notifies the workers.
- **Retry** resets the job (attempts 0, due now). For Inbox, thumbnail and document jobs it also
  sets the item back to waiting; otherwise their handler would skip an item already marked failed.
- **Dismiss** stamps `dismissed_at`: the failure leaves the list and the badge, and stays in the
  history.
- **Cleanup** runs every hour: done jobs after 7 days, dismissed failures after 30. Undismissed
  failures stay until someone looks at them.
- **The first retry delay** is configurable (`HOMY_JOB_RETRY_SECS`), so the e2e tests can watch a
  job fail for good within seconds; production keeps 30 s.
- **The badge** is one cheap count, polled every minute. It answers 0 to members, so the nav needs
  no role logic beyond hiding the link.
- **Polling**: the page refreshes every 3 s while something runs or waits, else every 10 s.

## Risks / Trade-offs
- The label query runs one subquery per row; lists are capped at 200 rows.
- Pausing holds every job of the household, including storage placement; the notice says so.
