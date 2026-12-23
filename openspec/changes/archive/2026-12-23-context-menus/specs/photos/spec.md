## ADDED Requirements

### Requirement: Compress one photo on request
The owner and admins SHALL be able to compress one photo or video now, from its menu in Photos or
Files, with the household's compression settings, even when the household stores originals. The
original SHALL be replaced only when the result is smaller. Photos SHALL say whether they are
compressed already.

#### Scenario: Compress one while the library stays original
- **WHEN** the owner compresses one photo and the household stores originals
- **THEN** that photo is stored compressed and the others stay as they were

#### Scenario: Already compressed
- **WHEN** the owner asks again for a photo already compressed
- **THEN** the server answers 409

#### Scenario: Members
- **WHEN** a member asks to compress a photo
- **THEN** the server answers 403
