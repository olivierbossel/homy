## ADDED Requirements

### Requirement: Edit a photo
The member who added a photo SHALL be able to edit it, as long as they can edit its space: crop, straighten,
turn, mirror, and change its brightness, contrast and color. The household's owner, its admins and other
members SHALL NOT, and SHALL NOT see Edit. The edit SHALL apply to the full-size photo and keep its date,
its place, its albums and its people. Its thumbnail SHALL show the edit. A phone that sent the photo SHALL
NOT send it again. A Live Photo SHALL only be edited as a copy, without its motion. Videos SHALL NOT be
edited.

#### Scenario: Crop a photo
- **WHEN** a member crops a photo they added, and saves
- **THEN** the timeline and the viewer show the cropped photo, on the same day and in the same albums

#### Scenario: Someone else's photo
- **WHEN** the household's owner opens a photo that another member added to the Family space
- **THEN** Edit isn't offered, and the server refuses an edit

#### Scenario: Back from the Trash
- **WHEN** a photo is deleted in Files and brought back
- **THEN** the member who added it can edit it, and nobody else

### Requirement: Versions of a photo
Each edit SHALL keep the photo before it as a version, and the original as long as the photo exists. Only the
member who added the photo SHALL see its versions and bring one back.

#### Scenario: What was cut stays private
- **WHEN** a member crops a photo shared with the Family
- **THEN** the others can't open the version before the crop
