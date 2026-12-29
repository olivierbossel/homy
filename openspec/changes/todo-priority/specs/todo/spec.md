## MODIFIED Requirements

### Requirement: Lists and sections
Members SHALL keep lists of tasks. A list SHALL be in one space, the member's own unless they pick another, and SHALL
be shared like any other item. A list MAY have sections, which its editors add, rename, reorder and delete. Deleting a
section SHALL keep its tasks, without a section. A list that a member can't see SHALL answer 404. The app SHALL show the lists beside the
tasks, by space, or in a row above them when the window is narrow.

#### Scenario: A private list
- **WHEN** a member makes a list without naming a space
- **THEN** it is in their own space, and another adult gets 404 for it

#### Scenario: Delete a section
- **WHEN** a member deletes the section "Garden" that has two tasks
- **THEN** both tasks are still on the list, without a section

#### Scenario: Lists beside the tasks
- **WHEN** a member opens Todo on a wide window
- **THEN** a panel lists "My tasks", then the lists under the name of their space, each with its menu

### Requirement: Tasks and sub-tasks
A task SHALL have a name and MAY have a description, a low, medium or high priority, one person, and a due date with an optional
time. It MAY have sub-tasks, which have the same, and no sub-tasks of their own. Tasks SHALL be movable within
a list, to another section and to another list; their sub-tasks SHALL go with them.

#### Scenario: One level
- **WHEN** a member adds a sub-task to a sub-task
- **THEN** the server answers 400

#### Scenario: Several at once
- **WHEN** a member pastes three lines in the field that adds tasks
- **THEN** three tasks are added

#### Scenario: A priority
- **WHEN** a member gives a task a high priority
- **THEN** the task shows "High" with a red flag, and medium and low ones have a color of their own

#### Scenario: Take it away
- **WHEN** a member sets the priority of a task to none
- **THEN** the task shows no flag

### Requirement: My tasks
The app SHALL open on the member's open tasks: those assigned to them, in every space they see, selected or not, and
those of their own lists that nobody is assigned to. They SHALL be grouped as overdue, today, this week, later and
without a date, those with the highest priority first in each group.

#### Scenario: A space that isn't selected
- **WHEN** Mom assigns a task in "Parents" to Dad, who hasn't selected "Parents"
- **THEN** it is in Dad's My tasks
