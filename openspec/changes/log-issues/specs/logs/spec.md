## ADDED Requirements

### Requirement: Issues
Errors that differ only by numbers, ids or quoted words SHALL be one issue, with its count, first and
last time, versions and households. Installation admins and their agents SHALL set it open, fixed in a
version, or ignored, and leave notes. A fixed issue SHALL open again when it happens in that version or a
later one. Owners SHALL see the issues of their household, without changing them and without words that
may come from others.

#### Scenario: The same error, many times
- **WHEN** a job fails 200 times for the same reason
- **THEN** one issue shows, with a count of 200

#### Scenario: The fix didn't hold
- **WHEN** an issue fixed in 1.4.0 happens on a server running 1.4.0
- **THEN** it is open again and says it came back

#### Scenario: Another version
- **WHEN** an issue fixed in 1.5.0 happens on a server running 1.4.0
- **THEN** it stays fixed

### Requirement: Alerts
Installation admins SHALL be told in their linked chats and by email about an issue that is new, came
back or happens much more than usual, at most once a day for each. An alert that can't be sent SHALL NOT
cause another.

#### Scenario: A new issue
- **WHEN** an error of a new kind happens
- **THEN** each installation admin gets one message, and their menu shows a problem to look at

### Requirement: Comparing
Agents that may read logs SHALL compare how often each issue happens in two periods or versions.

#### Scenario: Did the fix hold?
- **WHEN** an agent compares the day before a fix with the day after
- **THEN** it sees which issues are gone, new, or happen more or less often
