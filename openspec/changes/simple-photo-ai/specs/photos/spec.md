## ADDED Requirements

### Requirement: Documents suggested without AI
When documents among photos is simple, each new photo and those already in the library SHALL be
checked for a printed page without AI. A photo that looks like one SHALL be suggested to the members
who see it, unless documents to the Inbox is off in the Photos settings, and SHALL not move by
itself. A member who can edit it SHALL be able to send it to their Inbox, which takes it out of
Photos, or keep it, after which it SHALL not be suggested again.

#### Scenario: Sent to the Inbox
- **WHEN** a member sends a suggested photo to the Inbox
- **THEN** it is in their Inbox and no longer in Photos

#### Scenario: Kept
- **WHEN** a member keeps a suggested photo and the library is analysed again
- **THEN** it is not suggested again

### Requirement: Descriptions without AI
When photo descriptions are simple, a photo without a written description SHALL be described by its
place, date and named people, in the viewer's language, when its place or someone in it is known.

#### Scenario: Known place
- **WHEN** a member opens a photo taken in Geneva
- **THEN** it is described by its town and date

## MODIFIED Requirements

### Requirement: Photo search
Members SHALL be able to search photos by text, matching file names, captions, places, tags (in
English and French) and people's names, and, when an image embedding model is chosen, by what the
photo shows. Search SHALL be filterable by person, place, dates, kind and album, and SHALL return
only photos the viewer can see. When photo search is off, search by text SHALL be refused and its
field hidden; filters SHALL still work.

#### Scenario: Search in French
- **WHEN** a photo is tagged "dog" and a member searches "chien"
- **THEN** the photo is found

#### Scenario: No match
- **WHEN** a member searches for something no photo shows
- **THEN** no photo is returned

#### Scenario: Search off
- **WHEN** the owner turns photo search off
- **THEN** the Photos page has no search field, and opening a place still shows its photos
