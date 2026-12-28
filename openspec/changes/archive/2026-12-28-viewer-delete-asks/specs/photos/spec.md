## MODIFIED Requirements

### Requirement: Photo viewer
An open photo or video SHALL be shown alone over the dimmed page, as large as the window allows without
cropping it. Share, details, download, remove from the album and delete SHALL be on its top right corner. A
click beside the photo, Esc or a swipe down on a touch screen SHALL close it, and no close button SHALL be
visible; screen readers SHALL have one. The arrows of the keyboard and of the photo, and a swipe left or
right, SHALL go to the next and previous photo. Delete SHALL ask before
deleting.

#### Scenario: A wide photo
- **WHEN** a member opens a photo twice as wide as high in a 1200 × 800 window
- **THEN** it takes the width of the window less a small margin, with nothing around it but the dimmed page

#### Scenario: A click on the photo
- **WHEN** a member clicks the photo, then beside it
- **THEN** the first click keeps it open and the second closes it

#### Scenario: A swipe left
- **WHEN** a member swipes the photo to the left on a phone
- **THEN** the next photo comes in from the right; on the last photo, it goes back to its place

#### Scenario: A short swipe
- **WHEN** a member drags the photo down a little and lets go
- **THEN** it goes back to its place

#### Scenario: Delete, then a change of mind
- **WHEN** a member presses Delete on an open photo, then Cancel
- **THEN** the photo is kept and stays open
