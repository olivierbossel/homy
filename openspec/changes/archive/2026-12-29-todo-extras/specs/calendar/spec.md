## ADDED Requirements

### Requirement: Tasks in the calendar
When Todo is on, the calendar SHALL show the open tasks that have a due date, on their day and at their time, of the
lists of the selected spaces. A click SHALL open the task in Todo. The member SHALL be able to hide them, on each
device. Tasks SHALL NOT be in calendar feeds, CalDAV or links to calendars.

#### Scenario: Hide them
- **WHEN** a member unticks "Show tasks" in the calendar's Options menu
- **THEN** no task shows, also after a reload

#### Scenario: Todo is off
- **WHEN** the household turned Todo off
- **THEN** the calendar shows no task and offers no "Show tasks"
