## MODIFIED Requirements

### Requirement: Keyboard shortcuts
Pressing `g` then a module's letter SHALL open that module (`t` Today, `i` Inbox, `f` Files, `m`
Money, `d` Documents, `c` Calendar, `o` Contacts, `s` Shopping, `k` Todo, `p` Photos, `r` Chores),
`g j` Jobs, `g l` Shared, `g ,` Settings and `g h` Household settings. `?` SHALL list the shortcuts
of the apps that are on. Shortcuts SHALL NOT fire while the member types in a field or while a
dialog, menu or popover is open.

#### Scenario: Jump to the Inbox
- **WHEN** a member presses `g` then `i`
- **THEN** the Inbox opens with focus on the page

#### Scenario: Typing is not a shortcut
- **WHEN** a member types "gi" in a field
- **THEN** nothing but the field changes

#### Scenario: A page with shortcuts of its own
- **WHEN** a member presses `?` on Files
- **THEN** its own list is shown instead
