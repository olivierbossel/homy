## ADDED Requirements

### Requirement: Errors of the app
The app SHALL send its crashes and unexpected failures to the logs with the pattern of the screen, the
app's version, its platform and recent traces, once it is signed in and reaches the server. The member and
household SHALL come from the session. The server SHALL limit their size and number, and SHALL NOT keep
addresses or household content.

#### Scenario: A page crashes
- **WHEN** a page of the app fails while showing
- **THEN** a screen offers to try again, go to Today or report the problem, and an issue shows in the logs

#### Scenario: Offline
- **WHEN** the app fails while the server can't be reached
- **THEN** the error is sent once the server answers again

#### Scenario: Speaking for another household
- **WHEN** an app sends an error with another household or member in it
- **THEN** the entry carries the session's own

### Requirement: Reporting a problem
Any member SHALL report a problem in their own words from the user menu, from the message of an unexpected
failure and from the crash screen. The dialog SHALL say what is sent and that the household's owner and
the installation's admins can read it. The words SHALL NOT be in the logs.

#### Scenario: A member reports
- **WHEN** a member writes what went wrong and sends it
- **THEN** the household's owner and the installation's admins see their words, the screen, the version
  and what the app did just before

#### Scenario: Another household
- **WHEN** an owner opens the reports
- **THEN** only those of their household show, and a member who isn't an owner or admin gets none

#### Scenario: Handled
- **WHEN** an installation admin marks a report as handled
- **THEN** it leaves the open reports and the menu's count

#### Scenario: Telling the admins
- **WHEN** a report is made
- **THEN** the installation's admins are told once that there is one, without its words

### Requirement: Reports for agents
Agents that may read logs SHALL read the reports of the household, or of the installation for its admins,
with what the app did just before and the problems it met.

#### Scenario: From a report to its cause
- **WHEN** an agent opens a report made after a failed request
- **THEN** it gets the entries of that request and the issue they belong to

### Requirement: Readable crashes
Each release SHALL keep the source maps of its web app without serving them, with a script that turns a
crash's stack into files and lines of the source.

#### Scenario: Source maps stay private
- **WHEN** the web app is built
- **THEN** its folder holds no source map and its files don't point to one
