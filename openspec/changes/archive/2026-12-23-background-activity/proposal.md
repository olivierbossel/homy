## Why
Homy does a lot on its own: reading scans, making thumbnails, analysing photos, indexing documents,
filing to storage. Nothing showed it. When a provider was down or a storage unreachable, work failed
silently and the owner had no way to see it, retry it or hold it during a big import.

## What Changes
- **Settings → Activity** for the owner and admins:
  - a summary of each kind of job (running, waiting, failed, done today), with photo analysis
    progress;
  - a switch that pauses and resumes the household's background work;
  - what is running and waiting now;
  - failures with their error, Retry and Dismiss (or Dismiss all);
  - the last 7 days, a page at a time.
- A **sidebar alert** (and a dot on the phone's More button) while jobs have failed.
- Jobs of a turned-off app are hidden. Items in another member's private space stay unnamed.
- Finished jobs are deleted after 7 days, and dismissed failures after 30.
- Retrying a job also resets what it works on (an Inbox item, a photo, a document), so the retry
  isn't skipped.
- `HOMY_JOB_RETRY_SECS` sets the wait before a failed job's first retry (default 30 s).

## Capabilities
### New Capabilities
- `activity`: the Activity page, its alert, pause, retry and dismiss.

### Modified Capabilities
- `jobs`: paused households, retry, cleanup and a configurable retry delay.

## Impact
- Migration `0034_background_activity`: `households.jobs_paused_at`, `jobs.dismissed_at`, and an
  index.
- `homy-jobs`: `claim` skips paused households; `retry`, `cleanup`, `fail_with` and
  `WorkerBuilder::retry`.
- `homy-core/src/activity.rs`; `homy-api/src/routes/activity.rs` with an hourly cleanup.
- Client: `hooks/activity.ts`, `routes/settings-activity.tsx`, the nav alert, and EN/FR strings.
