## ADDED Requirements

### Requirement: Day, week and month views
The Calendar page SHALL show a day, a week from Monday or a month, chosen beside its title, and SHALL
remember the last view on the device. The previous and next controls SHALL move by what is shown, and
Today SHALL come back to the current day. Day and Week SHALL place events at their hours, side by side
when they overlap, with all-day items above them. Where seven columns don't fit, the week SHALL be a
list of its days.

#### Scenario: Week view
- **WHEN** a member picks Week
- **THEN** the seven days of the selected day's week show, with each event at its hours, and one click
  opens an event

#### Scenario: Come back
- **WHEN** a member who picked Week opens Calendar again on the same device
- **THEN** it opens on Week

#### Scenario: One day of the week
- **WHEN** a member picks a day's name in Week
- **THEN** that day shows alone in Day

#### Scenario: Phone
- **WHEN** a member opens Week on a phone
- **THEN** the days are one under the other, with their events in words, and the page doesn't scroll
  sideways

### Requirement: Add an event from free time
In Day and Week, a click on free time SHALL open a new event at that day and half hour, one hour long.
With the keyboard, each day SHALL be one control that opens a new event on it at 9:00.

#### Scenario: Click at two o'clock
- **WHEN** a member clicks Tuesday at 14:00
- **THEN** the new event starts on that Tuesday at 14:00 and ends at 15:00

### Requirement: The side panel stays in view
On a computer, the panel beside the calendar SHALL stay in view while the page scrolls, clear of the page
bar, and SHALL scroll by itself when it is taller than the window.

#### Scenario: Scrolled down
- **WHEN** a member scrolls the Calendar page down
- **THEN** the selected day's list and the calendars are still beside the calendar

### Requirement: An event keeps its length when its day changes
In the event form, another start date SHALL move the end date by as many days.

#### Scenario: Earlier day
- **WHEN** a member changes the date of a new one-hour event from the 28th to the 15th
- **THEN** it ends on the 15th
