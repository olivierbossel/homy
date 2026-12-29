## MODIFIED Requirements

### Requirement: Keyboard shortcuts
Pressing `g` then a module's letter SHALL open that module (`t` Today, `i` Inbox, `f` Files, `m`
Money, `d` Documents, `c` Calendar, `o` Contacts, `s` Shopping, `p` Photos, `r` Chores), `g j`
Jobs, `g l` Shared, `g ,` Settings and `g h` Household settings. `?` SHALL list the shortcuts, including the letters of the
apps that are on; a page with shortcuts of its own (Files) SHALL show its own list instead.
Shortcuts SHALL NOT fire while the member types in a field or while a dialog, menu or popover is
open.

#### Scenario: Jump to the Inbox
- **WHEN** a member presses `g` then `i`
- **THEN** the Inbox opens with focus on the page

#### Scenario: Typing is not a shortcut
- **WHEN** a member types "gi" in a field
- **THEN** nothing but the field changes

### Requirement: Profile menu
The profile menu SHALL show the member's name and email, then Settings, Shared, the installation (for its
administrators) and, set apart, Sign out.

#### Scenario: Who is signed in
- **WHEN** a member opens the profile menu
- **THEN** their name and email are at the top and Sign out is last
