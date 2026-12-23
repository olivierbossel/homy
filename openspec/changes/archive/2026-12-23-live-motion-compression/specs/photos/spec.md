## ADDED Requirements

### Requirement: A Live Photo's motion is compressed with it
When a Live Photo is compressed, the system SHALL also compress its motion with the household's
video settings when that makes it smaller, keep it playable, and still recognise the original
motion when a phone sends it again.

#### Scenario: Compress a Live Photo
- **WHEN** the owner compresses a Live Photo whose motion compresses to less
- **THEN** its motion is replaced by the smaller one, it still plays, the bytes saved count in the
  compression status, and a phone checking the original motion is told it is a duplicate
