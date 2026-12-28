## ADDED Requirements
### Requirement: Context menus in the calendar
In Day, Week, Month and the day's list, an item SHALL open a context menu that opens it and tells its
space. For an event in a calendar the member can change, the menu SHALL also delete it, after asking,
and, when it repeats, skip that occurrence. In Month, the rest of a day SHALL open a menu that adds an
event on that day or shows that day alone.

#### Scenario: Delete from the month
- **WHEN** a member right-clicks an event in Month, picks Delete and confirms
- **THEN** the event leaves the calendar

#### Scenario: Skip one occurrence
- **WHEN** a member picks "Skip this one" in the menu of a weekly event
- **THEN** only that occurrence leaves the calendar

#### Scenario: Add on a day
- **WHEN** a member opens the menu of a day in Month, by right click or with Shift+F10, and picks New event
- **THEN** the new event starts on that day

#### Scenario: An event the member can't change
- **WHEN** a member opens the menu of an event they are only invited to
- **THEN** Skip and Delete are not offered
