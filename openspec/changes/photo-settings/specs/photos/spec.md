## ADDED Requirements

### Requirement: Household Photos settings
The household SHALL have Photos settings, all on by default: a main analysis switch; people;
things and animals; descriptions; search by content; places; events with a minimum number of photos
(2 to 50, default 3) and a maximum gap (1 to 72 hours, default 8); duplicate suggestions; documents
to the Inbox; who manages people (members or admins, default members); the default space (Family or
Mine, default Family); the default album nesting (none by default); and video conversion. Every
member SHALL be able to read them; only the owner and admins SHALL change them. Turning an analysis
setting on SHALL analyse the photos already there. The Photos page SHALL hide the views of features
that are off.

#### Scenario: Member changes the settings
- **WHEN** a member who is not an admin saves the Photos settings
- **THEN** the server answers 403

#### Scenario: Invalid value
- **WHEN** the owner sets the events minimum to 1
- **THEN** the server answers 400

#### Scenario: Default space
- **WHEN** the default space is Mine and a member uploads a photo without naming a space or having a preference
- **THEN** the photo is in their own space

#### Scenario: Video conversion off
- **WHEN** video conversion is off and a video needs a transcode to play in browsers
- **THEN** the video is kept without a converted copy

## MODIFIED Requirements

### Requirement: Photo analysis
Every photo, and every video's poster, SHALL be analysed in the background once processed, with
the household's choices for faces, image embeddings, tags, captions and documents. A capability
turned off in the Photos settings, or all of them when analysis is off, SHALL count as not chosen.
A perceptual hash SHALL always be computed. When a choice changes, or a chosen local model finishes
downloading, the photos not yet analysed with the current choices SHALL be analysed in batches. A
model or provider that fails SHALL not stop the queue. Faces SHALL only be analysed with local
models. Members SHALL see how many photos are analysed, and an admin SHALL be able to queue the
photos that are missing.

#### Scenario: Choice changed
- **WHEN** the owner turns captions on with a provider while photos are already in the library
- **THEN** those photos are described in the background and the count reaches all of them

#### Scenario: Pending photos count
- **WHEN** a photo is still being processed
- **THEN** it counts in the total but not as analysed

#### Scenario: Descriptions off in Photos
- **WHEN** a describer is chosen but descriptions are off in the Photos settings
- **THEN** new photos get no caption, and turning descriptions back on describes them

### Requirement: People
Faces found in photos SHALL be grouped into people: a new face SHALL join the person of the nearest
close face on another photo, or make a new person. Grouping in a household SHALL happen one photo at
a time. Members SHALL be able to name, hide, merge people, take a face out of a person, and link a
person to a member or a contact; when the Photos settings say only admins manage people, only the
owner and admins SHALL; guests SHALL never change people. A person's photo count and cover SHALL use
only photos the viewer can see. The owner SHALL be able to delete every face and person of the
household.

#### Scenario: Two photos of the same face
- **WHEN** two photos with the same face are analysed at the same time
- **THEN** both faces belong to one person

#### Scenario: Merge
- **WHEN** a member merges one person into another
- **THEN** all the faces belong to the second person and the first is gone

#### Scenario: Only the owner deletes face data
- **WHEN** a member who is not the owner asks to delete all faces
- **THEN** the server answers 403

#### Scenario: Admins manage people
- **WHEN** only admins manage people and a member names a person
- **THEN** the server answers 403

### Requirement: Places
The GPS position of a photo (EXIF) or a video (ISO 6709 tag) SHALL be stored and, while places are
on in the Photos settings, named with the nearest town within 50 km and its country, from a list
bundled with the server; no position SHALL be sent elsewhere. Turning places off SHALL clear the
names, and turning them on SHALL name the photos again. Members SHALL see the places of their photos
with counts.

#### Scenario: Photo taken in Lisbon
- **WHEN** a photo with GPS coordinates in central Lisbon is processed
- **THEN** its place is Lisbon, Portugal

#### Scenario: Places off
- **WHEN** the owner turns places off
- **THEN** no photo has a place name, and turning places on names them again

### Requirement: Events
Photos taken close together (gaps under the household's maximum gap, 8 hours by default) SHALL be
shown as an event when there are at least the household's minimum (3 by default), newest first,
with their dates, place and covers, unless events are off in the Photos settings. A member SHALL be
able to turn an event into an album.

#### Scenario: Event to album
- **WHEN** a member makes an album from an event of three photos
- **THEN** a new album holds those three photos

#### Scenario: Two-photo events
- **WHEN** the owner sets the minimum to 2 and two photos were taken an hour apart
- **THEN** they make an event

### Requirement: Duplicates
Near-identical photos SHALL be grouped by perceptual hash, the best (largest, then newest) first,
so a member can keep it and delete the others, unless duplicate suggestions are off in the Photos
settings.

#### Scenario: Two sizes of the same photo
- **WHEN** the same picture is uploaded at two sizes
- **THEN** they form a group with the larger first

#### Scenario: Suggestions off
- **WHEN** duplicate suggestions are off
- **THEN** no group is returned
