## MODIFIED Requirements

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

## ADDED Requirements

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
