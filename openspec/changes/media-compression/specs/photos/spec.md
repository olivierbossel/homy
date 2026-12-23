## ADDED Requirements

### Requirement: Compressed storage
The owner and admins SHALL choose, in the household's Photos settings, whether photos and videos
are stored as they came (the default) or compressed, and how: the photo format (JPEG, WebP or
AVIF), quality 50 to 95, a longest side (2048, 3072, 4096 px or unchanged), which EXIF details
stay (all, all but the place, none), the video codec (H.264 or H.265), its CRF 18 to 34, a largest
size (720p, 1080p, 2160p or unchanged) and the sound's bitrate (96, 128 or 192 kbit/s). A choice
the server can't encode SHALL be refused. With compression on, each new photo and video SHALL be
compressed in the background, and the compressed file SHALL replace the original only when it is
smaller.

#### Scenario: A photo stored compressed
- **WHEN** compression is on and a member adds a large photo
- **THEN** the photo is stored as a smaller file in the chosen format and size, and the original is
  deleted

#### Scenario: Not smaller
- **WHEN** compressing a photo would not make it smaller
- **THEN** the original is kept

#### Scenario: Missing encoder
- **WHEN** the owner picks AVIF and the server's ffmpeg has no AVIF encoder
- **THEN** the server answers 400 and the app shows AVIF as not on this server

#### Scenario: Members read only
- **WHEN** a member opens the Storage settings or asks for the compression status
- **THEN** the settings are read-only and the status answers 403

### Requirement: Phones recognise compressed photos
A compressed photo SHALL keep the hash and size of the file first uploaded, and a phone that
offers that original again SHALL be told the photo is already backed up.

#### Scenario: Phone re-sends the original
- **WHEN** a photo was compressed and the phone checks the original's hash
- **THEN** the server answers that it already has it

### Requirement: Compress the library
The owner and admins SHALL see how many photos and videos are still stored as originals and their
size, get an estimate of the space compressing them would save, and compress them in the
background after confirming that originals are replaced. The work SHALL show on the Activity page.

#### Scenario: Estimate then compress
- **WHEN** the owner turns compression on, asks for an estimate and confirms compressing the
  library
- **THEN** the estimate shows the size after and the space saved, and once done every photo is
  stored compressed and the space saved is shown
