# photos Specification

## Purpose
TBD - created by archiving change photos. Update Purpose after archive.

## Requirements

### Requirement: Photo timeline
Members SHALL be able to add JPEG, PNG and WebP images to Photos, in their own space or the Family
space, within that space's quota. Other files SHALL be refused. The timeline SHALL list visible
photos newest first by the date taken (or added), and filter by space, month and album.

#### Scenario: Uploading a photo
- **WHEN** a member uploads a JPEG to the Family space
- **THEN** it is in every member's timeline, and a text file uploaded to Photos answers 400

### Requirement: Thumbnails and EXIF
After an upload, a background job SHALL make a JPEG thumbnail at most 512 pixels on its longest
side, turned upright from the EXIF orientation, and record the image size and the date taken. Until
then the thumbnail address SHALL serve the original.

#### Scenario: A rotated camera photo
- **WHEN** a 1600×900 photo with EXIF orientation 6 and date 2024:07:14 18:30:00 is uploaded by a member in Europe/Zurich
- **THEN** it is recorded as 900×1600, taken at 2024-07-14T16:30:00Z, with a 288×512 thumbnail

### Requirement: Albums
Members SHALL be able to create albums in their own space or the Family space, at the top or
inside another album they can see, up to 16 levels deep. They SHALL be able to add and remove
visible photos, and to rename, move (into another album, or to the top) and delete albums. An
album SHALL NOT move inside itself or one of its sub-albums. Deleting an album SHALL keep its
photos and move its sub-albums, and the photos filed in it, up to its parent. An album's count,
sub-album count and cover SHALL only use photos and albums the viewer can see; the cover MAY come
from a sub-album.

#### Scenario: A Family album with a private photo
- **WHEN** the owner adds a Family photo and their private photo to a Family album
- **THEN** another adult sees the album with 1 photo

#### Scenario: Sub-albums
- **WHEN** a member creates Lisbon inside Trips
- **THEN** Trips lists 1 sub-album, and moving Trips into Lisbon is refused

#### Scenario: A private sub-album
- **WHEN** Ana creates a private sub-album in a Family album
- **THEN** other members don't see it or its count, and can't file photos into it

### Requirement: Photos assistant tool
The assistant SHALL offer `find_photos`, which lists months and albums, or the photos of a month or
album, from what the member can see.

#### Scenario: Photos of a month
- **WHEN** a member asks the assistant for the photos of July 2024
- **THEN** `find_photos` returns the count and dates of the visible photos of 2024-07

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

### Requirement: Filing photos
Each photo SHALL have at most one home album: the album it is filed in, which is its folder on
connected storages. A member SHALL be able to file photos they can see in an album they can see.
They MAY give a pattern of `%year`, `%month`, `%month_name` and `%day`, with up to 4 levels
separated by `/`, which files each photo in sub-albums named from its date. Missing sub-albums
SHALL be created in the album's space. A photo still being processed SHALL be filed once its date
is read. Filing SHALL take a photo out of its previous home album; filing with no album SHALL
take it out of its album. The timeline SHALL list an album's photos, with those of its
sub-albums on request.

#### Scenario: File by year and month
- **WHEN** a photo taken in July 2024 is filed in Trips with `%year/%month`
- **THEN** it is in Trips › 2024 › 07, created for it, and listing Trips with its sub-albums
  includes it

#### Scenario: Unknown token
- **WHEN** a member files photos with the pattern `%week`
- **THEN** the API answers 400

#### Scenario: Photos added in an album
- **WHEN** a member adds photos while viewing an album
- **THEN** they are filed in that album
