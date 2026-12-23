## ADDED Requirements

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
