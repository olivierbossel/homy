## ADDED Requirements

### Requirement: Photos toolbar
Photos SHALL show its views, search, slideshow and selection on one row above the photos, and the albums
on a second row that scrolls sideways. On a phone the search SHALL take a row of its own, and the page
SHALL NOT scroll sideways. Every control SHALL have a name for screen readers and work with the keyboard.

#### Scenario: Many albums
- **WHEN** a member has more albums than fit the width
- **THEN** the albums stay on one row that scrolls, and the photos stay where they are

### Requirement: Adding photos from a window
"Add photos" SHALL open a window that takes photos and videos only, counts a Live Photo's still and motion
as one, and names the album the photos also go into.

#### Scenario: Not a photo
- **WHEN** a member drops a text file on Photos
- **THEN** it is refused with the formats Photos takes, and nothing is added

#### Scenario: In a Family album
- **WHEN** a member opens a Family album and presses "Add photos"
- **THEN** the window starts on Family and names the album
