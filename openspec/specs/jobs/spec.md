# jobs Specification

## Purpose
TBD - created by archiving change ai-core. Update Purpose after archive.

## Requirements

### Requirement: Durable background jobs
The server SHALL persist background work in Postgres. A worker SHALL run each job, with retries
and backoff, until it succeeds or uses up its attempts.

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
