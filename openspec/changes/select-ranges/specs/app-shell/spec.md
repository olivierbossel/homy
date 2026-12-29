## ADDED Requirements

### Requirement: Selecting several items
Wherever several items can be picked (Photos, Files, its Trash, the pages of a PDF), Cmd/Ctrl + click on an item SHALL
start selecting with it. While selecting, a click SHALL pick or drop an item, and Shift + click SHALL add every item
from the last one picked to this one, in the order shown, keeping those already picked. Esc SHALL stop selecting.
On photos and pages, Enter and Space SHALL do the same with the same keys.

#### Scenario: A range
- **WHEN** a member Cmd-clicks the third photo, then Shift-clicks the eighth
- **THEN** the six photos from the third to the eighth are selected

#### Scenario: Photos never shown
- **WHEN** a member picks a photo, goes to a date years before and Shift-clicks a photo there
- **THEN** every photo between the two is selected, those that were never on the screen too

#### Scenario: Stop
- **WHEN** a member presses Esc while selecting
- **THEN** nothing is selected, and a click opens an item again
