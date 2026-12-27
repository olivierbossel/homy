## MODIFIED Requirements

### Requirement: Navigation shell
Signed-in people SHALL see every module in a sidebar on wide screens and the most used
modules in a bottom dock on narrow screens, with the current module marked. The sidebar SHALL sit
directly on the page, without a background, border or shadow of its own, and SHALL mark the current
module with a soft neutral fill, quieter than the page's own actions. The current module SHALL stay
in view when the list is taller than the window. An "Ask Homy" bar and a ⌘K/Ctrl+K palette SHALL be
available on every screen.

#### Scenario: Keyboard palette
- **WHEN** a signed-in person presses ⌘K or Ctrl+K
- **THEN** a palette opens that can jump to any module or Settings

#### Scenario: Quiet sidebar
- **WHEN** a member opens Photos on a wide screen
- **THEN** the sidebar has no frame, and Photos is marked with a soft fill and full-strength text

#### Scenario: Short window
- **WHEN** the window is too short for the whole list and a member opens the last module
- **THEN** the list scrolls so that module is fully visible
