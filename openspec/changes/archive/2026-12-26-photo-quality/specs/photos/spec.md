## ADDED Requirements

### Requirement: Blurry photos
Photos where nothing is sharp SHALL be suggested, blurriest first, to members who can see them, until
one of them keeps or deletes each. A photo with a sharp subject before a blurry background SHALL NOT
be suggested. Homy SHALL NOT delete a photo by itself. Nothing SHALL be suggested when these
suggestions are off in the Photos settings.

#### Scenario: Keep
- **WHEN** a member keeps a blurry photo
- **THEN** it is not suggested to anyone again, also after another analysis

#### Scenario: Private photo
- **WHEN** a member has a blurry photo in their own space
- **THEN** it is suggested to them only

### Requirement: People named by hand
Members who manage people SHALL be able to say who is in a photo, picking someone or giving a name,
unless people are off in the Photos settings or faces are off. A name already used by a person the
member can see SHALL mean that person. People named by hand SHALL count in People, search and
filters like recognised ones, and stay when photos are analysed again. A member who keeps out of face
recognition SHALL NOT be named.

#### Scenario: The same name twice
- **WHEN** a member adds "Léa" to a photo, then "léa" to another
- **THEN** both photos are Léa's, and searching her name finds the two

#### Scenario: A member who keeps out
- **WHEN** someone adds the name of a member who keeps out of face recognition
- **THEN** the server answers 409

#### Scenario: A photo they can't change
- **WHEN** a member names someone on a photo of another member's own space
- **THEN** the server answers 404

## MODIFIED Requirements

### Requirement: Duplicates
Near-identical photos SHALL be grouped by perceptual hash, the best (largest, then sharpest) first,
so a member can keep it and delete the others, unless these suggestions are off in the Photos
settings. When the household chose a local model for it, shots taken within a minute of each other
that the model finds almost the same SHALL be grouped too.

#### Scenario: Two sizes of the same photo
- **WHEN** the same picture is uploaded at two sizes
- **THEN** they form a group with the larger first

#### Scenario: Two shots in a row
- **WHEN** the household uses a local model for duplicates and a member takes the same view twice,
  twenty seconds apart
- **THEN** the two shots form a group; the same view taken five minutes later is not in it

#### Scenario: Suggestions off
- **WHEN** duplicate suggestions are off
- **THEN** no group is returned

### Requirement: Photo analysis
Every photo, and every video's poster, SHALL be analysed in the background once processed, with
the household's choices for faces, image embeddings, tags, captions and documents. A capability
turned off in the Photos settings, or all of them when analysis is off, SHALL count as not chosen.
A perceptual hash and, except for videos, the photo's sharpness SHALL always be measured; photos
that a new version measures differently SHALL be measured again in the background after the update.

#### Scenario: Descriptions off in Photos
- **WHEN** a describer is chosen but descriptions are off in the Photos settings
- **THEN** new photos get no caption, and turning descriptions back on describes them

### Requirement: Photo details
Opening a photo SHALL show its caption, place, document kind, tags and the people in it; a member
SHALL be able to open a person from there, say that a person is not in it, or add one.

#### Scenario: Not this person
- **WHEN** a member says a face is not Léa
- **THEN** the face no longer belongs to Léa
