# photo-sync Specification

## Purpose
Defines how phones back up their photos and videos to Homy: devices, folder rules, uploads that
resume, and knowing which files are safe to remove from the phone.

## Requirements

### Requirement: Resumable uploads
The server SHALL accept a file in chunks: a member opens an upload with the file's name, size and
SHA-256, sends chunks each starting at the offset the server has reached, and can ask where the
upload stands. A chunk at another offset SHALL be refused with 409, except a chunk already
received, which SHALL be accepted without being written twice.

#### Scenario: Resume after a dropped connection
- **WHEN** a phone sends half of a file, loses the answer and sends that half again
- **THEN** the server keeps one copy, reports the offset reached, and the phone sends the rest

#### Scenario: Wrong offset
- **WHEN** a chunk starts past the offset the server has reached
- **THEN** the server answers 409 and the phone asks where the upload stands

### Requirement: Checks and limits on uploads
When a resumable upload is taken, the server SHALL check its size and SHA-256 and refuse a file
that doesn't match. Uploads SHALL be private to the member who opened them, refused to guests,
limited to `HOMY_MAX_VIDEO_MB` for videos and `HOMY_MAX_UPLOAD_MB` for other files, and thrown
away when unfinished after 24 hours.

#### Scenario: Corrupted file
- **WHEN** a complete upload's bytes don't match the SHA-256 given when it was opened
- **THEN** taking it fails with 400 and the upload is gone

#### Scenario: Expiry
- **WHEN** an upload is still unfinished 24 hours after it was opened
- **THEN** the server deletes it and its bytes

### Requirement: Devices
A member SHALL register each phone that backs up photos, with a name, a platform (`ios`, `android`
or `other`) and backup settings: Wi-Fi only, charging only, edited versions (original, edited or
both), smart sorting and videos, which default to Wi-Fi only, edited, smart sorting on and videos
on. The phone SHALL report how many assets wait and how many failed, and when a backup finished.

#### Scenario: Default settings
- **WHEN** a member registers a phone without choosing backup settings
- **THEN** it backs up on Wi-Fi only and sends edited versions, with smart sorting and videos on

### Requirement: Devices are private to their member
Devices are part of Photos: a member SHALL see and change only their own devices, and guests SHALL
have none. Forgetting a device SHALL keep its photos.

#### Scenario: Only my devices
- **WHEN** a member lists devices or opens another member's device
- **THEN** they see only their own; another's device answers 404, even to the owner

#### Scenario: Forget a device
- **WHEN** a member forgets a phone
- **THEN** the device and its asset map are removed and every photo it sent stays in Homy

### Requirement: Folder rules
Each device SHALL keep the list of its phone folders with, for each one, whether it is backed up,
the album its photos go to (or the timeline only), the space and an optional date pattern. A
pattern SHALL need an album, and the album SHALL be one the member can see.

#### Scenario: Camera roll into Phone by year
- **WHEN** the camera folder's rule says album "Phone", Family space, pattern `%year`, and the
  phone sends a photo taken in 2024 from that folder
- **THEN** the photo is in the Family space, filed in "Phone › 2024"

### Requirement: Knowing what Homy has
For a batch of phone assets (local id, version and SHA-256), the server SHALL answer for each one:
`backed_up` when Homy holds it, `changed` when Homy holds another version of it, `deleted` when
its copy on Homy was deleted, `duplicate` when a photo the member can see already has the same
content (from now on counted as backed up for this phone), or `new`.

#### Scenario: Same photo from a second phone
- **WHEN** an iPad checks a photo an iPhone already backed up
- **THEN** the answer is `duplicate` with the existing photo, and sending it anyway makes no copy

#### Scenario: Deleted on Homy
- **WHEN** a member deletes a backed-up photo in Homy and the phone checks it again
- **THEN** the answer is `deleted`, and the phone neither sends it again nor frees it

#### Scenario: Someone else's private photo
- **WHEN** a member's phone holds a photo that is only in another member's private space
- **THEN** the answer is `new`

### Requirement: Taking a phone asset
A complete upload sent as a phone asset SHALL become a photo or video filed by its folder's rule,
or a Live Photo's video joined to the still sent before it.

#### Scenario: Live Photo
- **WHEN** the phone sends a still, then its video with `version` `motion` and `motion_of` the
  still's local id
- **THEN** the photo becomes a Live Photo

### Requirement: Smart sorting
With smart sorting on, a screenshot SHALL go to the member's private Screenshots album and a photo
of a document or a receipt to the Inbox; with it off, both SHALL be photos like any other. With
smart sorting on, a phone photo sent in the last 24 hours that photo analysis finds to be a
document or a receipt SHALL also move to the Inbox, noting the device it came from.

#### Scenario: Receipt to the Inbox
- **WHEN** smart sorting is on and the phone sends a photo it flags as a document
- **THEN** an Inbox item is made from it and no photo

#### Scenario: Analysis finds a receipt
- **WHEN** smart sorting is on and analysis finds a phone photo to be a receipt
- **THEN** the photo becomes an Inbox item and the device's asset map points to no photo

### Requirement: Freeing up phone space
The server SHALL list the phone assets whose every version it recorded is still stored on Homy,
oldest first, optionally only those taken before a date, with their count and size. The phone
SHALL be able to forget assets it freed; their photos SHALL stay.

#### Scenario: Free up photos older than a date
- **WHEN** the phone asks for assets it can free taken before 1 January 2024
- **THEN** only assets taken before then whose copies are all on Homy are listed

### Requirement: Phone backup in Settings
Settings SHALL have a Phone backup tab, for members of a household with Photos on, listing the
member's phones with their platform, state (not started, waiting, failed, up to date), last backup
and what is backed up, and SHALL let them forget a phone after confirming.

#### Scenario: See and forget a phone
- **WHEN** a member opens Settings → Phone backup and forgets their old phone
- **THEN** it leaves the list and its photos stay in Photos

### Requirement: Streaming the rest of an upload
The server SHALL accept the rest of a resumable upload in one streamed request
(`PUT /api/uploads/{id}/rest` with `Upload-Offset`), with no body size limit, saving progress as
it goes so a cut request resumes from what arrived. It SHALL refuse an offset past what it
received and bytes past the upload's size.

#### Scenario: A whole file in one request
- **WHEN** a phone sends the rest of a 20 MB upload in one request from offset 0
- **THEN** the upload is complete and the phone can add the asset

#### Scenario: A cut request resumes
- **WHEN** the request is cut after 17 MB
- **THEN** the upload's offset is 17 MB and the next request may start there or earlier

#### Scenario: Wrong offset or too many bytes
- **WHEN** the offset is past what was received, or the body goes past the upload's size
- **THEN** the server answers 409 or 400 and keeps what it has

### Requirement: Background transfers on iOS
The iOS app SHALL hand the rest of any file bigger than one chunk to a background URLSession, so
iOS carries it on while the app is suspended, and SHALL finish the asset when the transfer ends,
including after iOS relaunches the app.

#### Scenario: A large video in the background
- **WHEN** the backup reaches a large video while the app runs in the background
- **THEN** iOS keeps uploading it after the app is suspended, and the asset is added on the next run
