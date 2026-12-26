## MODIFIED Requirements

### Requirement: Photo search
Members SHALL be able to search photos by text, matching file names, captions, places, tags (in
English and French) and people's names, and, when a model on this server indexes photos,
by what the photo shows. When an online service does the visual analysis, the server's default model
SHALL still index them. Search SHALL be filterable by person, place, dates, kind and album, and SHALL return
only photos the viewer can see. When visual analysis is off, search by text SHALL be refused and its
field hidden; filters SHALL still work.

#### Scenario: Search in French
- **WHEN** a photo is tagged "dog" and a member searches "chien"
- **THEN** the photo is found

#### Scenario: No match
- **WHEN** a member searches for something no photo shows
- **THEN** no photo is returned

#### Scenario: A service tags photos
- **WHEN** an online service does the visual analysis and the default model is on the server
- **THEN** the service tags new photos, and members still search them by description

#### Scenario: Search off
- **WHEN** the owner turns visual analysis off
- **THEN** the Photos page has no search field, and opening a place still shows its photos

### Requirement: Household Photos settings
The household SHALL have Photos settings, all on by default: a main analysis switch; people;
things and animals; documents and receipts; descriptions; search by content; places; events with a minimum number of
photos (2 to 50, default 3) and a maximum gap (1 to 72 hours, default 8); duplicate suggestions;
documents to the Inbox; who manages people (members or admins, default members); the default space
(Family or Mine, default Family); the default album nesting (none by default); and video
conversion.

#### Scenario: Documents off
- **WHEN** the owner turns documents and receipts off
- **THEN** no photo is suggested or marked as a document, and photos are still tagged and searched

#### Scenario: Invalid value
- **WHEN** the owner sets the events minimum to 1
- **THEN** the server answers 400

#### Scenario: Default space
- **WHEN** the default space is Mine and a member uploads a photo without naming a space or having a preference
- **THEN** the photo is in their own space

#### Scenario: Video conversion off
- **WHEN** video conversion is off and a video needs a transcode to play in browsers
- **THEN** the video is kept without a converted copy

### Requirement: Documents suggested without AI
When visual analysis is simple, or its model can't tell documents, each new photo and those already in the library SHALL be
checked for a printed page without AI. A photo that looks like one SHALL be suggested to the members
who see it, unless documents and receipts, or
documents to the Inbox, is off in the Photos settings, and SHALL not move by
itself. A member who can edit it SHALL be able to send it to their Inbox, which takes it out of
Photos, or keep it, after which it SHALL not be suggested again.

#### Scenario: Sent to the Inbox
- **WHEN** a member sends a suggested photo to the Inbox
- **THEN** it is in their Inbox and no longer in Photos

#### Scenario: Kept
- **WHEN** a member keeps a suggested photo and the library is analysed again
- **THEN** it is not suggested again
