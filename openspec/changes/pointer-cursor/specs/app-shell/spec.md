## ADDED Requirements

### Requirement: Pointer cursor on clickable elements
Everything a member can click SHALL show the pointer cursor: buttons, links, tabs, rows, menu items,
options, checkboxes, switches and their labels. Disabled controls SHALL NOT show it. Text fields
SHALL keep the text cursor, and handles to drag the grab cursor.

#### Scenario: Folder list in Documents
- **WHEN** a member moves the mouse over a folder in the list on the left of Documents
- **THEN** the cursor is a pointer

#### Scenario: Disabled button
- **WHEN** a button can't be used yet
- **THEN** the cursor over it is not a pointer
