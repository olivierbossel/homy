## ADDED Requirements

### Requirement: An event opens to be read
Opening an event SHALL show what it is about without any field to change: its days and hours, calendar,
repetition, place, meeting, reminders, guests and notes. Members who can change it SHALL reach its form
with Edit. Cancel SHALL go back to the view and forget what was typed. A new event SHALL open on its form.

#### Scenario: Read, then edit
- **WHEN** a member clicks an event of their calendar
- **THEN** its details are shown, and Edit opens its form

#### Scenario: One occurrence of a series
- **WHEN** a member opens the third occurrence of a weekly event
- **THEN** the view shows the day of that occurrence

#### Scenario: An event that can't be changed
- **WHEN** a member opens an event of a subscription, or one they are only invited to
- **THEN** its details are shown, without Edit or Delete
