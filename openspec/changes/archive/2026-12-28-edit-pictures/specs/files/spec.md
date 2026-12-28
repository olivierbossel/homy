## ADDED Requirements

### Requirement: Edit pictures
Members who can edit a space SHALL edit its JPEG, PNG, WebP and HEIC pictures in the app: crop, straighten,
turn, mirror, brightness, contrast and color, by touch, mouse or keyboard. The server SHALL apply the edit to
the full-size file and keep when and where it was taken. The edit SHALL be saved in place, with a version, or
as a copy in the same folder. An edited HEIC picture SHALL become a JPEG.

#### Scenario: Turn a scan
- **WHEN** a member opens a picture, turns it and saves
- **THEN** the file holds the turned picture, and the one before is among its versions

#### Scenario: A copy
- **WHEN** a member saves an edit of `plan.png` as a copy
- **THEN** `plan (copy).png` is beside it, and `plan.png` is unchanged

#### Scenario: Changed meanwhile
- **WHEN** a member saves an edit of a picture that someone else has just changed
- **THEN** nothing is overwritten, and the member may save a copy
