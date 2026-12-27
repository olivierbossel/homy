## MODIFIED Requirements

### Requirement: Household settings
Settings SHALL be two pages. **Settings** holds only what affects the member: preferences, digest,
usage, their mailboxes, linking their own chats, their phones, their agent/API tokens, and each
app's personal preferences. **Household settings** holds what applies to everyone in the
household: name and currency, members and invitations, apps, chat channels, AI, categories,
storage, and each app's household settings.

#### Scenario: Two pages
- **WHEN** the owner opens Settings
- **THEN** it lists only their own sections, and Household settings has its own entry at the
  bottom of the menu

#### Scenario: A guest's settings
- **WHEN** a guest opens Settings
- **THEN** it has no Email section (guests can't connect mailboxes) and `/settings/email` sends
  them to Preferences; Household settings shows them General and Members, like a member

### Requirement: Keyboard shortcuts
Pressing `g` then a module's letter SHALL open that module (`t` Today, `i` Inbox, `f` Files, `m`
Money, `d` Documents, `c` Calendar, `o` Contacts, `s` Shopping, `p` Photos, `r` Chores), `g j`
Jobs, `g ,` Settings and `g h` Household settings. `?` SHALL list the shortcuts, including the letters of the
apps that are on; a page with shortcuts of its own (Files) SHALL show its own list instead.
Shortcuts SHALL NOT fire while the member types in a field or while a dialog, menu or popover is
open.

#### Scenario: Jump to the Inbox
- **WHEN** a member presses `g` then `i`
- **THEN** the Inbox opens with focus on the page

#### Scenario: Typing is not a shortcut
- **WHEN** a member types "gi" in a field
- **THEN** nothing but the field changes
