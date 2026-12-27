## Decisions
- **Extend the queue, don't add another.** Pausing, stopping and progress are columns on `jobs`;
  paused and turned-off kinds are rows of `job_kind_settings`.
- **A heartbeat every 2 s** renews the lock, saves progress and reads what a manager asked, in one
  `UPDATE`. A `claim_id` per run means a worker that lost its job changes nothing.
- **Turns instead of chains.** A job over many items returns `Outcome::Again`: the same row goes to
  the back of the queue with its progress, so other jobs still get their turn.
- **Pausing is cooperative, stopping isn't.** A paused job ends after the item at hand. A stopped one is
  aborted, and programs it runs (ffmpeg) are killed. A model computation already under way finishes on
  its thread and its result is dropped.
- **What can't be stopped safely isn't.** Filing and deleting on a storage can only be paused; an
  import, invitations being sent, or a calendar or address book sync can be stopped only while they wait.
- **Off means skipped.** `enqueue` queues nothing for a kind that is off, unless a member asked for
  exactly that. Turning it on runs the same backfills as a model change does.
- **Estimates are measured.** A library job goes by its own pace, from 3 items and 5 seconds of work; a
  single job by the median of the last 50 of its kind, from 3. Otherwise no time is given.

## Risks
- A stopped library job is queued again at the next start of the server or change of model. The stop
  dialog says so and offers to turn the kind off.
