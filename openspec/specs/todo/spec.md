# todo Specification

## Purpose

Lists of tasks that members keep alone or together: who does what, by when, and what is left.

## Requirements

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
without a date, those with the highest priority first in each group.

#### Scenario: A space that isn't selected
- **WHEN** Mom assigns a task in "Parents" to Dad, who hasn't selected "Parents"
- **THEN** it is in Dad's My tasks

### Requirement: Todo around Homy
Today SHALL say how many of the member's tasks are due or overdue. The assistant, MCP and chats SHALL be able to read
lists and my tasks, and to add, change, complete, assign and comment on tasks for members who may.

#### Scenario: Ask in a chat
- **WHEN** a member asks to add "renew passports" to their list "Holidays"
- **THEN** the task is on that list

### Requirement: Repeating tasks
A task with a due date MAY repeat every so many days, weeks, months or years, counted from its due date or from the day
it is done. Completing it SHALL add the next one, never on a past day, with its sub-tasks open. Undoing SHALL remove the next one
when nobody changed it. A task whose due date is taken away SHALL no longer repeat.

#### Scenario: The end of the month
- **WHEN** a monthly task due on 31 January is completed, and the next one too
- **THEN** they are due on 28 February, then on 31 March

#### Scenario: Undo
- **WHEN** a member completes a weekly task and undoes it at once
- **THEN** the list has that task only, open

### Requirement: Messages about tasks
Members with a linked chat SHALL be told there of tasks due (at their time, or at 9:00 that day), of tasks given to
them, and of comments on the tasks they made, do or commented on. They SHALL never be told of what they did themselves,
nor of lists they no longer see. Each member SHALL be able to turn these messages off, and a member whose household
doesn't let them use chats SHALL get none.

#### Scenario: Given to someone
- **WHEN** Mom gives Dad a task, and Dad has linked Telegram
- **THEN** Dad gets one message that names Mom, the task and its list, and Mom gets none

#### Scenario: Turned off
- **WHEN** Dad turned the messages off
- **THEN** he gets no message when a task of his is due

### Requirement: Files on tasks
Members who may change a list SHALL be able to add files and photos to its tasks and to delete them. Everyone who sees
the list SHALL be able to open them, and nobody else. They SHALL count in the household's storage and be in its export.

#### Scenario: Outside the list
- **WHEN** a member who doesn't see the list asks for a file of one of its tasks
- **THEN** the server answers 404

### Requirement: Templates
Members SHALL be able to save a list as a template and to start a list from one. The copy SHALL have the sections, tasks
and sub-tasks, without people, dates, comments, files and completed tasks. Templates SHALL NOT be among the lists nor in
My tasks.

#### Scenario: Start from a template
- **WHEN** a member starts "Rome" from the template "Trip"
- **THEN** "Rome" has the sections and tasks of "Trip", and changing it leaves the template as it was

### Requirement: Links to lists
Members who are not guests SHALL be able to share a list by a link that opens without an account, under the rules of
Homy's other links: a name, an end, a password, stopping, and a guardian's approval for a child's. Visitors SHALL see the
sections, tasks, dates and what is done. People's names, descriptions, comments and files SHALL be shown only when the
link says so. Visitors SHALL complete and add tasks only when the link allows it and its creator still may.

#### Scenario: Only to read
- **WHEN** a visitor of a link made without options completes a task
- **THEN** the server refuses, and the answer that lists the tasks names nobody

#### Scenario: Stopped
- **WHEN** the member stops the link
- **THEN** its address says that it doesn't work any more

#### Scenario: Password
- **WHEN** a visitor opens a link with a password
- **THEN** neither the list nor its name shows before they give it

### Requirement: Rewards on tasks
A task, but not a sub-task, MAY carry a reward, offered under the rules of Rewards. Completing the task SHALL win it for the
assignee, else for who completed it; the task SHALL be completed at once, also while the win of a child waits for a
parent. A child's task that a parent completes SHALL be won at once. The next one of a repeating task SHALL carry the
same reward.

#### Scenario: A child completes a task
- **WHEN** a child completes a task with 5.00
- **THEN** the task is done, and 5.00 waits for a parent

#### Scenario: A visitor completes a task
- **WHEN** a visitor of a link completes a task with a reward
- **THEN** the win of its assignee waits for a parent; without an assignee nothing is won, and the link never shows
  a reward

#### Scenario: Rewards is turned off
- **WHEN** a member completes a task with a reward while Rewards is off
- **THEN** the task is done, and nothing is won
