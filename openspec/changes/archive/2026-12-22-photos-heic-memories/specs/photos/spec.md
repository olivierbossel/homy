## ADDED Requirements

### Requirement: HEIC photos
Photos SHALL accept HEIC/HEIF images, show them as JPEG in the timeline and lightbox, and give
the original file on download.

#### Scenario: Upload from an iPhone
- **WHEN** a member uploads `IMG_0001.HEIC` without a media type
- **THEN** it is stored as `image/heic`, its thumbnail and view are JPEG, and Download returns
  the original HEIC

#### Scenario: No converter
- **WHEN** the server has no HEIC converter
- **THEN** the photo is marked failed and its original can still be downloaded

### Requirement: On this day
The platform SHALL list the photos a member can see that were taken on today's date in earlier
years, using the member's time zone, and Today SHALL show them grouped by how many years ago.

#### Scenario: A photo from two years ago
- **WHEN** a ready photo was taken on this day two years ago
- **THEN** Today's Photos card shows it under "2 years ago" and opening it shows it in Photos

#### Scenario: Private photos stay private
- **WHEN** another member took a private photo on this day last year
- **THEN** it is not among the member's memories
