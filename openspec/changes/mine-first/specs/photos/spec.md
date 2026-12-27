## MODIFIED Requirements

### Requirement: Household Photos settings
The household SHALL have Photos settings, all on by default: a main analysis switch; people;
things and animals; documents and receipts; descriptions; search by content; places; events with a minimum number of
photos (2 to 50, default 3) and a maximum gap (1 to 72 hours, default 8); duplicate suggestions;
documents to the Inbox; who manages people (members or admins, default members); the default space
(Family or Mine, default Mine); the default album nesting (none by default); and video
conversion.

#### Scenario: Documents off
- **WHEN** the owner turns documents and receipts off
- **THEN** no photo is suggested or marked as a document, and photos are still tagged and searched

#### Scenario: Invalid value
- **WHEN** the owner sets the events minimum to 1
- **THEN** the server answers 400

#### Scenario: Default space
- **WHEN** nobody chose a default space and a member uploads a photo without naming a space
- **THEN** the photo is in their own space

#### Scenario: Household default is Family
- **WHEN** the household's default space is Family and a member without a preference uploads a photo
- **THEN** the photo is in the Family space

#### Scenario: Video conversion off
- **WHEN** video conversion is off and a video needs a transcode to play in browsers
- **THEN** the video is kept without a converted copy
