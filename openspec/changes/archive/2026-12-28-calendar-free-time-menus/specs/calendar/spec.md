## MODIFIED Requirements

### Requirement: Context menus in the calendar
In Day, Week, Month and the day's list, an item SHALL open a context menu that opens it and tells its
space. For an event, the menu SHALL also join its meeting and open its place when it has them, duplicate it
and copy it. For an event in a calendar the member can change, it SHALL also move it to another calendar,
delete it, after asking, and, when it repeats, skip that occurrence. The free time of Day and Week, a day of
Month and a day's heading SHALL open a menu that adds an event in each calendar the member can write to, by
space, adds an all-day event, pastes the copied event, shows the day or the week, and shows or hides
calendars.

#### Scenario: Delete from the month
- **WHEN** a member right-clicks an event in Month, picks Delete and confirms
- **THEN** the event leaves the calendar

#### Scenario: Skip one occurrence
- **WHEN** a member picks "Skip this one" in the menu of a weekly event
- **THEN** only that occurrence leaves the calendar

#### Scenario: Add on a day
- **WHEN** a member opens the menu of a day in Month, by right click or with Shift+F10, and picks
  New event in Personal
- **THEN** the new event starts on that day

#### Scenario: An event the member can't change
- **WHEN** a member opens the menu of an event they are only invited to
- **THEN** Skip, Move and Delete are not offered

#### Scenario: Add at a time
- **WHEN** a member right-clicks Wednesday at 14:30 in Week and picks New event in Work
- **THEN** the new event starts on Wednesday at 14:30, in the calendar Work

#### Scenario: Paste an event with guests
- **WHEN** a member copies a weekly event that has guests and pastes it on Thursday at 14:00
- **THEN** one event as long as the original starts then, without guests, and nobody is notified

#### Scenario: Duplicate
- **WHEN** a member duplicates an event
- **THEN** the form of a new event opens with the same details, and nothing is added until they save it

#### Scenario: Move to another calendar
- **WHEN** a member moves a repeating event to another calendar
- **THEN** the whole series is in that calendar
