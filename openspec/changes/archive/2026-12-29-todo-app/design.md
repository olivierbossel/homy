# Design

## Beside Chores, not instead
Chores has periods, rewards and a parent's approval. Todo has lists, spaces and dates. In French Chores is already
"Tâches", so Todo is "À faire".

## Only the list has a space
Sections, tasks and comments follow their list. Nothing has to be moved with it, and one check decides who sees them.

## Who can be assigned
Everyone who sees the list's space, a child's guardians included. The database takes tasks back from people who no
longer see them (triggers on the list's space, the members of a space and those of the household), so no way of moving
a list or leaving a space can forget it.

## Read-only members
They can tick what is assigned to them, and comment. Without this, nobody could give a task to a reader.

## My tasks doesn't follow the selected spaces
A space someone adds a member to isn't selected at first. A task given to them there would stay hidden.

## Sub-tasks are tasks with a parent
One level, on the parent's list, without comments. Completing a task completes its open sub-tasks at the same moment;
that shared moment is how undoing it opens the same ones again, and leaves those done earlier.

## Order
Positions are whole numbers, written again for the whole section when something moves, with the list locked.
