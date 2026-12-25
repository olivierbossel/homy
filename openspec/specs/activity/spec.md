# activity Specification

## Purpose
Lets the owner and admins follow a household's background work, retry or dismiss what failed,
pause it, and learn of failures without looking for them.

## Requirements

### Requirement: Background activity page
The owner and admins SHALL see the household's background work in Settings → Activity:
- for each kind of job, how many are running, waiting, failed and done in the last day, with photo
  analysis progress;
- the jobs running and waiting;
- failures not dismissed, with their error and attempts;
- the jobs finished or failed in the last 7 days, newest first.

#### Scenario: Failure shown
- **WHEN** reading a scan fails on every attempt
- **THEN** the owner sees it under Failures with the file's name, the error and "Attempt 5 of 5"

### Requirement: Who sees which jobs
Jobs of apps that are off SHALL be hidden. A job SHALL be named by what it works on, except items
in another member's private space. Other members SHALL get 403.

#### Scenario: App off
- **WHEN** the owner turns Photos off
- **THEN** photo jobs disappear from the page and the badge

#### Scenario: Member
- **WHEN** a member who is not an admin opens the Activity routes
- **THEN** the server answers 403 and Settings has no Activity tab

### Requirement: Retry and dismiss
The owner and admins SHALL be able to retry a failed job, which runs it again from its first
attempt and sets what it works on back to waiting. They SHALL be able to dismiss one failure or all
of them; a dismissed failure SHALL leave the list and the badge and stay in the history.

#### Scenario: Retry a scan
- **WHEN** the owner retries a failed Inbox job
- **THEN** the item is read again and the job runs again from attempt 1

### Requirement: Pause background work
The owner and admins SHALL be able to pause and resume the household's background work. While it is
paused, new and waiting jobs SHALL wait, jobs running SHALL finish, and the page SHALL say since when
it is paused.

#### Scenario: Pause, upload, resume
- **WHEN** the owner pauses, a photo is uploaded, then the owner resumes
- **THEN** the photo's job waits while paused and runs once resumed

### Requirement: Failure alert
While the household has undismissed failures, the owner and admins SHALL see an alert in the
sidebar (a dot on the phone's More button and a link in its sheet) that opens Settings → Activity.
Other members SHALL not see it.

#### Scenario: Alert goes away
- **WHEN** the owner dismisses the last failure
- **THEN** the alert disappears
