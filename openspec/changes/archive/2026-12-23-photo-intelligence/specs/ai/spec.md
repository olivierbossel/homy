## ADDED Requirements

### Requirement: Photo analysis in Settings
Settings → AI SHALL show how far photo analysis has come (photos analysed of the total, faces and
people found) to every member. An admin SHALL be able to queue the photos not yet analysed, and the
owner SHALL be able to delete all face data after confirming. Provider calls for photos SHALL be
recorded as AI usage of kind `photos`.

#### Scenario: Member sees progress
- **WHEN** a member who is not an admin opens Settings → AI
- **THEN** they see the progress and counts but no button to delete face data
