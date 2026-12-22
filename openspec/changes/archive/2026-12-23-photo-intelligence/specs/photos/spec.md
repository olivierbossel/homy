## ADDED Requirements

### Requirement: Photo analysis
Every photo, and every video's poster, SHALL be analysed in the background once processed, with
the household's choices for faces, image embeddings, tags, captions and documents. A perceptual
hash SHALL always be computed. When a choice changes, or a chosen local model finishes downloading,
the photos not yet analysed with the current choices SHALL be analysed in batches. A model or
provider that fails SHALL not stop the queue. Faces SHALL only be analysed with local models.
Members SHALL see how many photos are analysed, and an admin SHALL be able to queue the photos that
are missing.

#### Scenario: Choice changed
- **WHEN** the owner turns captions on with a provider while photos are already in the library
- **THEN** those photos are described in the background and the count reaches all of them

#### Scenario: Pending photos count
- **WHEN** a photo is still being processed
- **THEN** it counts in the total but not as analysed

### Requirement: People
Faces found in photos SHALL be grouped into people: a new face SHALL join the person of the nearest
close face on another photo, or make a new person. Grouping in a household SHALL happen one photo at
a time. Members SHALL be able to name, hide, merge people, take a face out of a person, and link a
person to a member or a contact; guests SHALL not change people. A person's photo count and cover
SHALL use only photos the viewer can see. The owner SHALL be able to delete every face and person
of the household.

#### Scenario: Two photos of the same face
- **WHEN** two photos with the same face are analysed at the same time
- **THEN** both faces belong to one person

#### Scenario: Merge
- **WHEN** a member merges one person into another
- **THEN** all the faces belong to the second person and the first is gone

#### Scenario: Only the owner deletes face data
- **WHEN** a member who is not the owner asks to delete all faces
- **THEN** the server answers 403

### Requirement: Places
The GPS position of a photo (EXIF) or a video (ISO 6709 tag) SHALL be stored and named with the
nearest town within 50 km and its country, from a list bundled with the server; no position SHALL be
sent elsewhere. Members SHALL see the places of their photos with counts.

#### Scenario: Photo taken in Lisbon
- **WHEN** a photo with GPS coordinates in central Lisbon is processed
- **THEN** its place is Lisbon, Portugal

### Requirement: Events
Photos taken close together (gaps under 8 hours) SHALL be shown as an event when there are at least
three, newest first, with their dates, place and covers. A member SHALL be able to turn an event into
an album.

#### Scenario: Event to album
- **WHEN** a member makes an album from an event of three photos
- **THEN** a new album holds those three photos

### Requirement: Photo search
Members SHALL be able to search photos by text, matching file names, captions, places, tags (in
English and French) and people's names, and, when an image embedding model is chosen, by what the
photo shows. Search SHALL be filterable by person, place, dates, kind and album, and SHALL return
only photos the viewer can see.

#### Scenario: Search in French
- **WHEN** a photo is tagged "dog" and a member searches "chien"
- **THEN** the photo is found

#### Scenario: No match
- **WHEN** a member searches for something no photo shows
- **THEN** no photo is returned

### Requirement: Duplicates
Near-identical photos SHALL be grouped by perceptual hash, the best (largest, then newest) first,
so a member can keep it and delete the others.

#### Scenario: Two sizes of the same photo
- **WHEN** the same picture is uploaded at two sizes
- **THEN** they form a group with the larger first

### Requirement: Photo details
Opening a photo SHALL show its caption, place, document kind, tags and the people in it; a member
SHALL be able to open a person from there or say a face is not that person.

#### Scenario: Not this person
- **WHEN** a member says a face is not Léa
- **THEN** the face no longer belongs to Léa
