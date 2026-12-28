## MODIFIED Requirements
### Requirement: Add an event from free time
In Day and Week, a click on free time SHALL open a new event at that day and half hour, one hour long.
With a mouse or a pen, a drag over free time SHALL open a new event that starts and ends where the drag
did, by quarters of an hour and at least half an hour long, and SHALL show its times meanwhile. Escape
SHALL give up the drag. With the keyboard, each day SHALL be one control that opens a new event on it at
9:00.

#### Scenario: Click at two o'clock
- **WHEN** a member clicks Tuesday at 14:00
- **THEN** the new event starts on that Tuesday at 14:00 and ends at 15:00

#### Scenario: Drag from two to a quarter to four
- **WHEN** a member drags on Tuesday from 14:00 down to 15:45
- **THEN** the new event starts on that Tuesday at 14:00 and ends at 15:45

#### Scenario: Drag upward
- **WHEN** a member presses at 13:30 and drags up to 12:15
- **THEN** the new event starts at 12:15 and ends at 14:00

#### Scenario: Past what is shown
- **WHEN** a member holds a drag at the bottom of the hours
- **THEN** the hours scroll, down to midnight

#### Scenario: Change of mind
- **WHEN** a member presses Escape during a drag
- **THEN** no event opens
