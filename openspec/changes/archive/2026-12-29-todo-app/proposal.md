# Todo: lists of tasks to share

## Why
Homy has no place for what members have to do. Chores is about children's jobs, rewards and pocket money: it has
no lists, spaces, dates or comments. Members want lists they can share, with tasks given to someone.

## What Changes
- An eighth app, **Todo**: lists in a space, with sections, tasks, sub-tasks and comments.
- A task has a name, a description, an Important flag, one person and a due date with an optional time.
- **My tasks**: what is assigned to the member, or on their own lists, by when it is due.
- A Today pill, a digest section, the palette, and tools for the assistant, MCP and chats.
- A list is shared like every other item, with Share….

## Impact
- Specs: new `todo`; `apps`, `spaces`, `digests`.
- Server: `apps/todo/`, `routes/apps/todo.rs`, migration 0189, the registries of apps, spaces and exports.
- App: `apps/homy/src/apps/todo/`, `packages/core/src/apps/todo.ts`.
- Later (`todo-extras`): repeating tasks, reminders, the calendar, files, templates and public links.
