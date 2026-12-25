# jobs Specification

## Purpose
Defines how the server runs work in the background so that it survives restarts and failures.

## Requirements

### Requirement: Durable background jobs
The server SHALL persist background work in Postgres. A worker SHALL run each job, with retries
and backoff, until it succeeds or uses up its attempts. The wait before the first retry SHALL be
configurable (30 seconds by default) and SHALL double with each attempt, up to an hour. Jobs of a
household whose work is paused SHALL wait until it is resumed. Finished jobs SHALL be deleted after
7 days, and dismissed failures after 30 days.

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

#### Scenario: Crashed worker
- **WHEN** a job has been running for longer than the lease
- **THEN** another worker can claim it again

#### Scenario: Paused household
- **WHEN** a household's work is paused and one of its jobs is due
- **THEN** no worker claims it until the work is resumed

#### Scenario: Old jobs forgotten
- **WHEN** the cleanup runs
- **THEN** done jobs older than 7 days and failures dismissed more than 30 days ago are deleted
