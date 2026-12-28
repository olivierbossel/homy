## ADDED Requirements

### Requirement: Command palette
⌘P and ⌘K (Ctrl+P and Ctrl+K on Windows and Linux) SHALL open and close the command palette on every signed-in screen; on
a phone a search button in the header SHALL open it. Before the member types, it SHALL list what the page on screen
offers, the apps that are on, and what can be added. Typing SHALL find, whatever case and accents, those and also the
sections of apps, the settings pages the member has, their spaces and households, reporting a problem, the shortcuts and
signing out, by name, by place or by another word for them, the closest first. It SHALL NOT offer what the member can't
do, what an app that is off does, or a page action that deletes. Everything SHALL work with the keyboard alone, and what is picked SHALL run
once the palette has closed.

#### Scenario: A part of an app
- **WHEN** a member presses ⌘P, types "budg" and presses Enter
- **THEN** Money › Budget opens with focus on the page

#### Scenario: What the page does
- **WHEN** a member in Photos opens the palette, types "new album" and presses Enter
- **THEN** the palette closes and the new album window opens with its focus

#### Scenario: Add from anywhere
- **WHEN** a member in Contacts picks "New event" in the palette
- **THEN** the calendar opens with the new event form

#### Scenario: A plain member
- **WHEN** a member who is neither owner nor admin types "new chore" or "storage"
- **THEN** neither the new chore command nor the storage settings are offered

### Requirement: The palette learns
The palette SHALL move up the commands the member chooses often and lately, among those that match about as well. It
SHALL keep only the commands' ids, counts and dates, on the device, for each member and household, and never what was typed.

#### Scenario: A habit
- **WHEN** a member who picked "New contact" types "new" again
- **THEN** "New contact" is the first command

### Requirement: Ask Homy from the palette
The palette SHALL always offer to ask Homy what is typed: last, or first when the text ends with a question mark, when nothing
else matches, or when it was opened from the Ask bar.

#### Scenario: A question
- **WHEN** a member types "what is due this week?" in the palette and presses Enter
- **THEN** the assistant opens with that question

## MODIFIED Requirements

### Requirement: Navigation shell
Signed-in people SHALL see every module in a sidebar on wide screens and the most used
modules in a bottom dock on narrow screens, with the current module marked. The sidebar SHALL sit
directly on the page, without a background, border or shadow of its own, and SHALL mark the current
module with a soft neutral fill, quieter than the page's own actions. The current module SHALL stay
in view when the list is taller than the window. An "Ask Homy" bar and the command palette SHALL be
available on every screen.

#### Scenario: Keyboard palette
- **WHEN** a signed-in person presses ⌘P or ⌘K (Ctrl on Windows and Linux)
- **THEN** the command palette opens, ready to type in

#### Scenario: Quiet sidebar
- **WHEN** a member opens Photos on a wide screen
- **THEN** the sidebar has no frame, and Photos is marked with a soft fill and full-strength text

#### Scenario: Short window
- **WHEN** the window is too short for the whole list and a member opens the last module
- **THEN** the list scrolls so that module is fully visible
