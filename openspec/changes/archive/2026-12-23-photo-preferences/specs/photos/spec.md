## ADDED Requirements

### Requirement: Member Photos preferences
Each member SHALL have their own Photos preferences, kept across devices: thumbnail size (small,
medium, large), grouping (day, month, year), oldest first, the view the page opens on (all, mine,
family), hiding screenshots and documents, details shown in the viewer, when Live Photos move
(hover, press, never), videos with sound, download format (original or compatible), slideshow
seconds (2 to 30) and videos, their default space and album for uploads, On this day, a digest
line for new Family photos, and hidden people. A member's default space SHALL win over their
general default space, which wins over the household's Photos default.

#### Scenario: Invalid slideshow
- **WHEN** a member sets a slideshow to 1 second
- **THEN** the server answers 400

#### Scenario: My uploads in my space
- **WHEN** a member chooses their own space and uploads without naming a space
- **THEN** the photo is private to them

#### Scenario: Preferences stay
- **WHEN** a member groups by year and reloads the page
- **THEN** the timeline is still grouped by year

### Requirement: Me in the photos
A member SHALL be able to say which person they are; a person SHALL be at most one member, and a
member at most one person. A member SHALL be able to keep out of face recognition: their faces are
deleted, new faces like theirs are not kept, their person is not listed, and no one can link them to
another person meanwhile. Guests SHALL not change who they are.

#### Scenario: Someone else's person
- **WHEN** a member says they are a person linked to another member
- **THEN** the server answers 409

#### Scenario: Keep out
- **WHEN** a member keeps out and a new photo of them is analysed
- **THEN** no face of that photo is kept and their person is not listed

### Requirement: Slideshow
Members SHALL be able to play the photos shown as a slideshow, each photo for their chosen seconds,
videos played to their end or skipped as they chose, with previous, next and pause.

#### Scenario: Slideshow moves on
- **WHEN** a member starts a slideshow of two photos at 2 seconds
- **THEN** it shows the second photo after 2 seconds

### Requirement: Compatible downloads
A download SHALL be the original file, or with the compatible format the JPEG of a HEIC photo or
the H.264 copy of a converted video.

#### Scenario: JPEG stays JPEG
- **WHEN** a member downloads a JPEG photo in the compatible format
- **THEN** they get the JPEG

## MODIFIED Requirements

### Requirement: On this day
The platform SHALL list the photos a member can see that were taken on today's date in earlier
years, using the member's time zone, leaving out photos that show a person the member hid, and
Today SHALL show them grouped by how many years ago unless the member turned On this day off.

#### Scenario: A photo from two years ago
- **WHEN** a ready photo was taken on this day two years ago
- **THEN** Today's Photos card shows it under "2 years ago" and opening it shows it in Photos

#### Scenario: Private photos stay private
- **WHEN** another member took a private photo on this day last year
- **THEN** it is not among the member's memories

#### Scenario: Hidden person
- **WHEN** a member hid a person who is in a photo taken on this day last year
- **THEN** the photo is not among the member's memories
