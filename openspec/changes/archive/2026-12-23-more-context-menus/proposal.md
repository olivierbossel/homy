## Why
The context-menu guideline says every item a member acts on opens a menu with its actions. The first
pass covered Files, Photos, Shopping, Contacts, Chores and the Inbox. People, duplicates, and the
lists in Settings (members, phones, storages, failed background jobs) still need one or two clicks
per action.

## What Changes
- Photos → People: right click or long press a person to open them, name or rename them, merge them
  ("Same person as…") or hide them (for members who manage people).
- Photos → Duplicates: each copy offers "Keep only this one" and Delete.
- Settings → Members: Manage and Remove, for those who can.
- Settings → Devices: Forget, after the same confirmation.
- Settings → Storage: Test now, Edit and Remove, after the same confirmation.
- Settings → Activity: a failed job offers Retry, Copy the error and Dismiss.
- The buttons stay for keyboard and screen-reader users.

## Impact
- Client only: `apps/photos/insights.tsx`, `routes/settings*.tsx`, i18n EN/FR.
- e2e: `context-menus.spec.ts`, `activity.spec.ts`.
