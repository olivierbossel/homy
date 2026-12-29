## ADDED Requirements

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
