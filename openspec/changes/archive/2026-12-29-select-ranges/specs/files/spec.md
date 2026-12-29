## MODIFIED Requirements

### Requirement: Selection and keyboard
A member SHALL select items with Shift-click or Shift-arrows, draw a rectangle in Icons, select all, or
tick items in Select mode, on any screen. Cmd/Ctrl-click SHALL start Select mode with the item, and a selection SHALL
be draggable in it. The keyboard SHALL move
between items, open them (Enter), go up (Backspace), show Quick Look (Space), and list its shortcuts
(`?`). Each item, the pane's background and each breadcrumb segment SHALL open a context menu, and
the same actions SHALL be in each pane's "…" menu.

#### Scenario: Range selection
- **WHEN** a member Cmd/Ctrl-clicks one file and Shift-clicks another
- **THEN** both and the files between them are selected, and the download button offers them as
  one ZIP

#### Scenario: Back up a folder
- **WHEN** a member presses Backspace in `Pictures`, in `House`
- **THEN** `House` opens with `Pictures` selected
