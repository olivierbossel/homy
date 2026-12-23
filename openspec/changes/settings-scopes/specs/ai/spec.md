## MODIFIED Requirements

### Requirement: Photo analysis in Settings
Household settings → AI SHALL show the owner and admins how far photo analysis has come (photos
analysed of the total, faces and people found). An admin SHALL be able to queue the photos not yet
analysed, and the owner SHALL be able to delete all face data after confirming. Provider calls for
photos SHALL be recorded as AI usage of kind `photos`.

#### Scenario: Member sees progress
- **WHEN** an admin who is not the owner opens Household settings → AI
- **THEN** they see the progress and counts but no button to delete face data; a plain member has
  no AI section in Household settings
