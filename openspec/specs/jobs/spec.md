# jobs Specification

## Purpose
Defines how the server runs work in the background so that it survives restarts and failures.

## Requirements

### Requirement: Durable background jobs
The server SHALL persist background work in Postgres. A worker SHALL run each job, with retries
and backoff, until it succeeds, is stopped or uses up its attempts. The wait before the first retry
SHALL be configurable (30 seconds by default) and SHALL double with each attempt, up to an hour. A
running job SHALL renew its lock, so that another worker takes it over only when its worker is gone.
Jobs of a household or of a kind that is paused, and jobs paused on their own, SHALL wait until they
are resumed. Finished and stopped jobs SHALL be deleted after 7 days, and dismissed failures after 30
days.

#### Scenario: Job succeeds
- **WHEN** a job is enqueued and its handler succeeds
- **THEN** the job is marked done

#### Scenario: Job fails and retries
- **WHEN** a handler fails and the job has attempts left
- **THEN** the job is re-queued with a later `run_at` and its error is recorded

#### Scenario: Attempts exhausted
- **WHEN** a handler fails on the final attempt
- **THEN** the job is marked failed

#### Scenario: Concurrent workers
- **WHEN** two workers claim jobs at the same time
- **THEN** each job is claimed by at most one worker

#### Scenario: Long job
- **WHEN** a job runs for longer than the lease
- **THEN** its worker keeps it and it runs once

#### Scenario: Crashed worker
- **WHEN** a running job's lock hasn't been renewed for the lease (a minute)
- **THEN** another worker can claim it again

#### Scenario: Server restarted
- **WHEN** the server stops or crashes during a library analysis and starts again
- **THEN** the same job goes on at once, and no second one is queued

#### Scenario: Paused household
- **WHEN** a household's work is paused and one of its jobs is due
- **THEN** no worker claims it until the work is resumed

#### Scenario: Old jobs forgotten
- **WHEN** the cleanup runs
- **THEN** done and stopped jobs older than 7 days and failures dismissed more than 30 days ago are
  deleted

### Requirement: Work in turns with progress
A job that works through many items SHALL be one job that takes turns with the others, and SHALL
record how many items are done of how many. Paused while it runs, it SHALL stop after the item at hand
and later go on where it was.

#### Scenario: Library analysis
- **WHEN** 200 photos are to be analysed
- **THEN** one job goes from 0 to 200, and a scan sent meanwhile is read before it ends

#### Scenario: Paused and resumed
- **WHEN** such a job is paused after 80 items and resumed
- **THEN** it goes on with the 81st and no item is done twice

### Requirement: Stopping a job
A job asked to stop SHALL end within seconds, with the programs it runs. What it worked on SHALL read
as failed rather than being processed, and the job SHALL be able to run again.

#### Scenario: Stopped scan
- **WHEN** a manager stops the reading of a scan
- **THEN** the job is marked stopped, isn't counted as a failure, and the scan can be read again

#### Scenario: Its worker is gone
- **WHEN** a job asked to stop has no worker any more
- **THEN** it is marked stopped and doesn't run again

### Requirement: Kinds of work turned off
While a household has turned a kind of work off, nothing of it SHALL be queued, except what a member
asks for by name. Turning it on SHALL queue what was skipped.

#### Scenario: Photos added while analysis is off
- **WHEN** photos are added while photo analysis is off, and it is turned on again
- **THEN** the photos are analysed then

### Requirement: External syncs are jobs
Every external calendar and address book that is due SHALL be synced by a job of its own, one at a time
for each. A problem with the account SHALL show on the calendar or address book and not count as a failed
job. While these syncs are paused or off, nothing SHALL sync on its own, and a member can still ask for a
sync.

#### Scenario: Calendar due
- **WHEN** an external calendar was last synced 15 minutes ago
- **THEN** a job syncs it, and no second one is queued while it waits or runs

#### Scenario: Server down
- **WHEN** the calendar's server doesn't answer
- **THEN** the calendar shows the error, no failure is counted, and it is tried again 15 minutes later

#### Scenario: Syncs turned off
- **WHEN** the owner turned external calendars off and a member presses "Sync now"
- **THEN** that calendar is synced
