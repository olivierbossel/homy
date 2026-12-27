## REMOVED Requirements

### Requirement: Background activity page
**Reason**: replaced by the Jobs page.
**Migration**: `/household/activity` goes to `/jobs`.

### Requirement: Pause background work
**Reason**: replaced by "Pausing, stopping and turning off".
**Migration**: none.

### Requirement: Failure alert
**Reason**: replaced by the Jobs indicator.
**Migration**: none.

## MODIFIED Requirements

### Requirement: Who sees which jobs
Every member but guests SHALL see the household's jobs; guests SHALL get 403. Jobs of apps that are off
SHALL be hidden. A job SHALL be named by what it works on, except items the viewer can't open, which
read "A private item". Failures and their errors SHALL show only to the owner and admins, and only
they SHALL control jobs.

#### Scenario: App off
- **WHEN** the owner turns Photos off
- **THEN** photo jobs disappear from the page and the indicator

#### Scenario: Member
- **WHEN** a member who is not an admin opens the Jobs page
- **THEN** they see what runs, with progress, without failures or controls, and the server answers 403
  to any control

### Requirement: Retry and dismiss
The owner and admins SHALL be able to retry a failed or stopped job, which runs it again from its first
attempt and sets what it works on back to waiting. They SHALL be able to dismiss one failure or all
of them; a dismissed failure SHALL leave the list and the indicator and stay in the history.

#### Scenario: Retry a scan
- **WHEN** the owner retries a failed Inbox job
- **THEN** the item is read again and the job runs again from attempt 1

## ADDED Requirements

### Requirement: Jobs page
The Jobs page SHALL show:
- the jobs running, each with its progress, the time it has run and about how long is left;
- the jobs waiting, by kind of work, with how many and about how long they need;
- the models the server is downloading, with speed and time left; the server's admin can cancel one;
- for the owner and admins, failures not dismissed, and each kind of work with its controls;
- the jobs finished, stopped or failed in the last 7 days, newest first, with how long they took.
  Mail, calendar and address book checks that went well are counted with their kind of work instead.

A time SHALL be given only when enough was done to measure it.

#### Scenario: Time left
- **WHEN** a library analysis has done 40 of 100 photos in 40 seconds
- **THEN** it shows 40 of 100 and about a minute left

#### Scenario: Not enough to go by
- **WHEN** a library analysis has done 2 photos
- **THEN** it says the time left is being estimated

### Requirement: Jobs indicator
The sidebar SHALL always have a Jobs entry, and the phone's header one while there is something to
see. It SHALL say what runs and how far it has come, or else that jobs are paused. To the owner and
admins it SHALL also say how many failed, beside what runs. It SHALL open the Jobs page.

#### Scenario: Something runs
- **WHEN** the photo library is being analysed
- **THEN** the entry reads "Photo library analysis · 42%"

#### Scenario: Alert goes away
- **WHEN** the owner dismisses the last failure
- **THEN** the entry no longer shows failures

### Requirement: Pausing, stopping and turning off
The owner and admins SHALL be able to:
- pause and resume everything, a kind of work, or one job. A running job that does a single thing
  finishes instead;
- stop a job after confirming, except work that would leave things half done: filing to storage never,
  an import, invitations or a calendar or address book sync only while they wait;
- turn off kinds of work Homy can do without, which stops their jobs, and turn them on again.

#### Scenario: Pause, upload, resume
- **WHEN** the owner pauses everything, a photo is uploaded, then the owner resumes
- **THEN** the photo's job waits while paused and runs once resumed

#### Scenario: Stop a library analysis
- **WHEN** the owner stops the analysis of the library
- **THEN** the dialog says it can start again by itself and offers to turn photo analysis off

#### Scenario: Essential work
- **WHEN** the owner looks at the reading of scans
- **THEN** it can be paused and not turned off
