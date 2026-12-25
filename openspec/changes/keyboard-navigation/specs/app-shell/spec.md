## ADDED Requirements

### Requirement: Keyboard focus is always visible
Every control a member can reach with the keyboard SHALL show the same focus outline (2px solid
Ember, outside the element, following its corners) when it has keyboard focus, and SHALL NOT show
it after a mouse click or a tap. Menu items and options SHALL show focus with their highlight.
Controls that appear on hover SHALL also appear when focused.

#### Scenario: Tab shows the outline
- **WHEN** a member moves to a button with Tab
- **THEN** the button shows the Ember focus outline

#### Scenario: A click does not
- **WHEN** a member clicks a button that stays on the page
- **THEN** the button has focus but shows no outline

#### Scenario: Every page
- **WHEN** a member walks any module or settings page with Tab
- **THEN** every stop is visible on screen and shows the focus outline

### Requirement: Skip to content and focus after navigation
"Skip to content" SHALL be the first Tab stop of every signed-in screen and SHALL move focus to the
page. When a member opens another module from the navigation, the palette or a shortcut, focus
SHALL move to the new page; moves inside a module, redirects and the first load SHALL leave focus
where it is.

#### Scenario: Skip the sidebar
- **WHEN** a member presses Tab on a new screen, then Enter
- **THEN** focus is on the page, and the next Tab reaches its first control

### Requirement: Keyboard shortcuts
Pressing `g` then a module's letter SHALL open that module (`t` Today, `i` Inbox, `f` Files, `m`
Money, `d` Documents, `c` Calendar, `o` Contacts, `s` Shopping, `p` Photos, `r` Chores), `g ,`
Settings and `g h` Household settings. `?` SHALL list the shortcuts, including the letters of the
apps that are on; a page with shortcuts of its own (Files) SHALL show its own list instead.
Shortcuts SHALL NOT fire while the member types in a field or while a dialog, menu or popover is
open.

#### Scenario: Jump to the Inbox
- **WHEN** a member presses `g` then `i`
- **THEN** the Inbox opens with focus on the page

#### Scenario: Typing is not a shortcut
- **WHEN** a member types "gi" in a field
- **THEN** nothing but the field changes

### Requirement: Context menus from the keyboard
Shift+F10 or the Menu key SHALL open the context menu of the item that has focus, as a right click
does, with its first action focused.

#### Scenario: Shopping item actions
- **WHEN** a member focuses a shopping item and presses Shift+F10
- **THEN** the item's menu opens with its first action focused, and Esc closes it

### Requirement: Arrow keys in collections
In long collections (photos, documents, the Inbox, contacts, shopping items, bills, subscriptions)
the arrow keys SHALL move focus between items (↑/↓ to the row above or below, ←/→ between items of
a grid) and Home and End to the first and last item. Tab SHALL still move to the next control.

#### Scenario: Through a list
- **WHEN** a member focuses the first shopping item and presses ↓, then End, then Home
- **THEN** focus moves to the second item, then the last, then the first
