# photos Specification

## Purpose
TBD - created by archiving change photos. Update Purpose after archive.

## Requirements

### Requirement: Photo timeline
Members SHALL be able to add JPEG, PNG, WebP and HEIC images, and MP4, MOV, M4V, WebM and 3GP
videos, to Photos, in their own space or the Family space, within that space's quota. Videos MAY
be up to `HOMY_MAX_VIDEO_MB`, images up to `HOMY_MAX_UPLOAD_MB`. Other files SHALL be refused. The
timeline SHALL list visible photos and videos newest first by the date taken (or added), and
filter by space, month and album.

#### Scenario: Uploading a photo
- **WHEN** a member uploads a JPEG to the Family space
- **THEN** it is in every member's timeline, and a text file uploaded to Photos answers 400

#### Scenario: Uploading a video
- **WHEN** a member uploads an MP4
- **THEN** it is listed as a video, with its length once processed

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

### Requirement: Video processing
The system SHALL read a video's length, size and capture date, and make a poster used as its
thumbnail. When the original isn't playable by browsers (any codec but H.264, VP8, VP9 or AV1, or
H.264 in a QuickTime file), it SHALL make an H.264 MP4 copy to play from. Without ffmpeg, videos
SHALL be kept and downloadable without a poster, and the server SHALL say that video support is
missing. Deleting a video SHALL delete its poster, thumbnail and copy.

#### Scenario: An iPhone HEVC video
- **WHEN** a member uploads an HEVC `.MOV`
- **THEN** it plays from an H.264 MP4

#### Scenario: No ffmpeg
- **WHEN** the server has no ffmpeg and a member opens Photos with a video
- **THEN** the video is listed without a poster and the page says the server needs ffmpeg

### Requirement: Video playback
A member SHALL get, for a video or Live Photo they can see, a link that plays it without a session
for 6 hours. The link SHALL answer byte ranges with 206, the whole file without a range, and 416
past the end. A changed or expired link SHALL answer 403. Stills SHALL have no such link.

#### Scenario: Seeking in a video
- **WHEN** a player asks the link for bytes 0–99
- **THEN** it gets 206 with those 100 bytes and the file's size in `Content-Range`

#### Scenario: Another member's private video
- **WHEN** a member asks for a link to another member's private video
- **THEN** the API answers 404

### Requirement: Live Photos
A member SHALL be able to add a motion video to a still they can see, which makes it a Live
Photo; videos SHALL not get one. The app SHALL pair a still and a video uploaded together under
the same name (`IMG_1234.HEIC` and `IMG_1234.MOV`). The lightbox SHALL play the motion on hover,
press or the Live button.

#### Scenario: Uploading a Live Photo
- **WHEN** a member adds `IMG_0042.png` and `IMG_0042.MOV` together
- **THEN** one Live Photo is added, and its lightbox has a Live button that plays the motion
