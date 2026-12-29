# todo Specification

## Purpose

TBD - created by archiving change todo-app. Update Purpose after archive.

## Requirements

### Requirement: Lists and sections
Members SHALL keep lists of tasks. A list SHALL be in one space, the member's own unless they pick another, and SHALL
be shared like any other item. A list MAY have sections, which its editors add, rename, reorder and delete. Deleting a
section SHALL keep its tasks, without a section. A list that a member can't see SHALL answer 404.

#### Scenario: A private list
- **WHEN** a member makes a list without naming a space
- **THEN** it is in their own space, and another adult gets 404 for it

#### Scenario: Delete a section
- **WHEN** a member deletes the section "Garden" that has two tasks
- **THEN** both tasks are still on the list, without a section

### Requirement: Tasks and sub-tasks
A task SHALL have a name and MAY have a description, an Important flag, one person, and a due date with an optional
time. It MAY have sub-tasks, which have the same, and no sub-tasks of their own. Tasks SHALL be movable within
a list, to another section and to another list; their sub-tasks SHALL go with them.

#### Scenario: One level
- **WHEN** a member adds a sub-task to a sub-task
- **THEN** the server answers 400

#### Scenario: Several at once
- **WHEN** a member pastes three lines in the field that adds tasks
- **THEN** three tasks are added

### Requirement: Dates from words
The field that adds tasks SHALL read a day and a time written in English or French, show them before the task is
added, and take them out of its name.

#### Scenario: Tomorrow at two
- **WHEN** a member adds "Call the plumber tomorrow 14:00"
- **THEN** the task is "Call the plumber", due tomorrow at 14:00

### Requirement: Completing
Completing a task SHALL record who did it and when, and SHALL complete its open sub-tasks, after asking when there are
some. Undoing SHALL open again the task and the sub-tasks completed with it. Completed tasks SHALL be folded at the end
of the list.

#### Scenario: Undo
- **WHEN** a task with one sub-task done yesterday and one open is completed, then undone
- **THEN** the task and the second sub-task are open, and the first is still done

### Requirement: Assigning
A task SHALL only be assigned to someone who sees its list. When they no longer see it, because the list moved or they
left its space or the household, the task SHALL be assigned to nobody.

#### Scenario: Not in the space
- **WHEN** Mom assigns a task of a list she shares with Léa to Dad
- **THEN** the server answers 400

#### Scenario: Leaving the space
- **WHEN** Léa leaves the space of the list
- **THEN** her tasks on it are assigned to nobody

### Requirement: Members who only read
A member who can only read the list's space SHALL be able to comment, and to complete tasks assigned to them and
their sub-tasks. Any other change SHALL get 403.

#### Scenario: Tick what is mine
- **WHEN** a reader completes a task assigned to them, then renames it
- **THEN** the first is done, and the second is answered 403

### Requirement: Comments
Members who see a task SHALL be able to comment on it. The author SHALL be able to change and delete their comment, and
an editor of the list to delete any.

#### Scenario: Someone else's words
- **WHEN** a member changes the comment of another
- **THEN** the server answers 403

### Requirement: My tasks
The app SHALL open on the member's open tasks: those assigned to them, in every space they see, selected or not, and
those of their own lists that nobody is assigned to. They SHALL be grouped as overdue, today, this week, later and
without a date, the important ones first in each group.

#### Scenario: A space that isn't selected
- **WHEN** Mom assigns a task in "Parents" to Dad, who hasn't selected "Parents"
- **THEN** it is in Dad's My tasks

### Requirement: Todo around Homy
Today SHALL say how many of the member's tasks are due or overdue. The assistant, MCP and chats SHALL be able to read
lists and my tasks, and to add, change, complete, assign and comment on tasks for members who may.

#### Scenario: Ask in a chat
- **WHEN** a member asks to add "renew passports" to their list "Holidays"
- **THEN** the task is on that list
