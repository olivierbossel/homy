## ADDED Requirements

### Requirement: Adding in one line
The palette SHALL offer to add what a line in English or French clearly asks: "add" or "buy" something to the member's
first shopping list, or a title with a day or a time as an event in their default calendar. It SHALL say what and when before
Enter, add it without leaving the page, and offer to undo it and to open it. It SHALL offer nothing when the line isn't clear or
the app is off.

#### Scenario: Shopping
- **WHEN** a member types "add oat milk" and presses Enter
- **THEN** oat milk is on their list, and Undo takes it off

#### Scenario: Event
- **WHEN** a member types "dentist tomorrow 14:30"
- **THEN** the palette shows the event with its date, from 14:30 to 15:30, and Enter adds it to their own calendar

### Requirement: Acting on what the palette finds
On an item it finds, the palette SHALL list what the member may do to it, by ⌘Enter (Ctrl+Enter), right click or long press: call, email
or copy a contact, mark a bill paid or open again, tick a shopping item or a chore, download or share a photo, a document or a file.
Escape SHALL go back to the results. Nothing listed SHALL delete.

#### Scenario: Pay a bill
- **WHEN** a member finds a bill, presses ⌘Enter and chooses "Mark paid"
- **THEN** the palette closes, the bill is paid and the member is told

#### Scenario: A chore of someone else
- **WHEN** a child finds a chore given to another member
- **THEN** the palette offers no way to tick it
