## Context
Settings grew one tab per feature. Personal and household tabs sat side by side, and three apps
added a settings sheet with "Me" and "Household" tabs. The user asked for a clear separation, even
for the owner. They chose two pages, household settings only in Household settings, personal app
preferences in Settings, and a minimal household page for plain members.

## Decisions
- **Two pages, one layout.** `SettingsLayout({ group })` renders either page. A wide screen shows
  the section list beside the open section. A phone shows the list first, and a section opens on
  its own with a back link. Each section has its own URL, so links and the back button work.
- **Visibility lives in core.** `settingsSections(group, ctx)` gives the sections a member sees:
  role, enabled apps, phone backup, and which apps have preferences or settings. It is pure and
  unit tested. A section the member may not see redirects to the page's first section.
- **Apps declare both panels.** `settings` is the household's (owner and admins). `preferences` is
  mine. The page wraps either in a `Section` titled with the app's name, and links to the other one
  when the member may open it.
- **Calendar's personal part** is the Zoom connection, moved out of the household panel, with an
  empty state when none is connected.
- **Channels split.** The household page connects the bot and number. Messaging in Settings links
  my own chats, or points the owner and admins to the setup.
- **Old links.** `/settings?tab=x` maps through `legacySettingsTab`: Channels goes to the household
  page for managers and to Messaging for others. `?open=settings` on an app goes to my preferences.

## Risks
- Plain members lose the read-only views of AI, Apps and the apps' household settings. This is the
  user's choice ("minimal"). The server still answers their reads.
