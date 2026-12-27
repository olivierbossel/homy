## Why
Homy does a lot in the background (scans, photos, faces, storage), but only the owner and admins can
see it, deep in Settings. Nothing says what runs now, how far it has come or how long it takes, and
the only control is pausing everything.

## What Changes
- A Jobs entry in the sidebar and the phone's header shows what runs, with its progress. It opens a
  Jobs page, which replaces Settings → Activity.
- Every member but guests sees running and waiting jobs with progress and time left. Failures and all
  controls are for the owner and admins.
- They can pause, resume and stop a job, and pause a kind of work or turn it off. Turned on again, it
  catches up.
- Work on a whole library is one job with progress, not a chain of small ones.
- Model downloads show on the page; the server's admin can cancel them.
- Running jobs renew their lock: a long one is no longer started twice, and a crashed one restarts
  after a minute instead of ten.

## Non-goals
- Priorities, or choosing how many jobs run at once.
- Scheduling jobs at a time of day.
- Reminders, digests and chat replies: they are instant and stay outside the queue.

## Impact
- Specs: `jobs`, `activity`, `app-shell`, `photos`.
- Code: `homy-jobs`, `homy-core/src/activity.rs` and the long jobs, the activity routes, the Jobs page
  and the shell.
- Migration 0160.
