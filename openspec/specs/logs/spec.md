# logs Specification

## Purpose
Keeps what happens on the server so that its admins, household owners and AI agents can find out why
something went wrong.

## Requirements

### Requirement: What is kept
The server SHALL keep warnings, errors and panics; requests that change something, fail or take more
than 2 seconds; the start, end, retry and failure of jobs; and calls to services outside Homy. Each entry
SHALL carry the household, member, space, app, route or job it belongs to when known, and the server's
version. Keeping logs SHALL never delay or fail what a member does.

#### Scenario: A failed job
- **WHEN** a job fails for the last time
- **THEN** an error named `job.failed` is kept with its household, app, job and reason

#### Scenario: Ordinary reading
- **WHEN** a member opens a list and full detail is off
- **THEN** nothing is kept

### Requirement: Traces
Everything one action causes SHALL share a trace: its request, the jobs it queues and their calls. Each
answer SHALL carry its trace in `X-Trace-Id`.

#### Scenario: From a request to its job
- **WHEN** a member uploads a document
- **THEN** the trace of the answer finds the request and the job that read the document

### Requirement: No household content
Logs SHALL NOT hold passwords, tokens, email addresses, IBANs, the secret part of links, request bodies,
or the message of a refused request.

#### Scenario: Share link
- **WHEN** someone opens a share link that doesn't work
- **THEN** the entry names the route without the link's token

### Requirement: Who reads logs
Installation admins SHALL read all logs. A household's owner SHALL read those of the household, except
entries in spaces they don't see. For another member's entry whose space isn't known, the owner SHALL
see only its technical fields. Anyone else, and any API token, SHALL get 403.

#### Scenario: A member's own space
- **WHEN** a member changes something in their own space
- **THEN** the owner's logs don't show it, and the installation admin's do

#### Scenario: Not the owner
- **WHEN** a household admin who isn't the owner asks for the logs
- **THEN** the response is 403 and the app shows no Logs section

#### Scenario: An API token
- **WHEN** an owner's API token asks for the logs
- **THEN** the response is 403

### Requirement: Finding entries
Logs SHALL be filtered by time, level, household, member, space, app, source, event, code, route, job,
trace and words, newest first, a page at a time. A page and a trace SHALL be copied as text for an AI
agent.

#### Scenario: Errors of an app
- **WHEN** an admin filters on errors in Documents
- **THEN** only those show, and opening one shows its whole trace in order

### Requirement: Keeping logs within limits
Days older than the retention SHALL be forgotten, then the oldest days while logs take more than the
space allowed. When today alone takes more, only warnings and errors SHALL be kept. Deleting a household
SHALL delete its logs. Backups and exports SHALL leave logs out.

#### Scenario: Too much in a day
- **WHEN** today's entries take more than the space allowed
- **THEN** new warnings and errors are still kept and the rest is not

### Requirement: Agents read logs
Agents allowed to read logs SHALL get tools for an overview of problems, a search, the whole of one
action and the server's health. They SHALL read what the member may read, the installation's logs only
for its admins. Only an owner or an installation admin, signed in to the app, SHALL allow it. Each reading
SHALL be logged, and answers SHALL be marked as data, not instructions.

#### Scenario: Why did mail stop syncing?
- **WHEN** an owner asks their agent and the mail server refuses the password
- **THEN** the overview shows the failures and their trace leads to the refused sign-in

#### Scenario: Older tokens
- **WHEN** an API token wasn't made to read logs
- **THEN** the endpoint lists no log tool for it
