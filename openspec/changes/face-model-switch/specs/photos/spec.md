## ADDED Requirements
### Requirement: People survive a change of face model
When a photo is read again for faces, with the same or another model, a face found at the same place as a
known one SHALL keep its person, and SHALL stay hidden or no one's when a member said so. A named person
the model doesn't find SHALL stay on the photo. A face close to nobody found while photos of known people are
still to be read SHALL be grouped once the library is done.

#### Scenario: Another face model
- **WHEN** the owner chooses another face model in a household with named people and corrected faces
- **THEN** once the photos are read again, the same people have the same photos and the corrections stand

#### Scenario: Photos added meanwhile
- **WHEN** a photo of Léa is added before the library is read with the new model
- **THEN** it ends up with Léa, not with a new person

### Requirement: Keeping out survives a change of face model
A member who keeps out of face recognition SHALL stay out whichever face model the household uses, in the photos
already there and in new ones. When no model on the server can tell whether a new face is theirs, it SHALL only be
kept if it belongs to someone Homy knows.

#### Scenario: Another face model
- **WHEN** a member keeps out and the owner chooses another face model, then the first one again
- **THEN** no face of theirs is kept, and other people keep theirs

#### Scenario: The former model was deleted
- **WHEN** the admin deleted the only model that knows a member who keeps out
- **THEN** faces of that member are not kept, and people Homy knows are still recognised

## MODIFIED Requirements
### Requirement: Letting face recognition back in finds the member again
When a member who kept out of face recognition lets it back in, the system SHALL find their faces
again in the photos analysed with a face model still on the server, in the background, without changing
other people's faces, and SHALL then delete the signatures kept while they were out.

#### Scenario: Back in after keeping out
- **WHEN** a member keeps out, a photo of them is added, and they let face recognition back in
- **THEN** their person has their faces again, in the photo added meanwhile too, other people keep
  their faces, and their signatures are deleted

#### Scenario: Back in after a change of face model
- **WHEN** the face model changed while a member kept out, and they let face recognition back in
- **THEN** their person has their faces again
