## Converting HEIC
No maintained pure-Rust HEVC decoder exists, and linking libheif would make every build need it.
`heif::to_jpeg` writes the bytes to a temp file and runs `heif-convert -q 90` (Debian package
`libheif-examples`, in the Docker image), falling back to `sips` on macOS. Both apply the HEIF
rotation, so the EXIF orientation is not applied again; the EXIF date is read from the original
(kamadak-exif reads HEIF containers). Without a converter the photo is marked failed and its
original stays downloadable.

## Renditions
`photos::content` serves one of three renditions: the original (download), the view (the JPEG
preview when there is one, else the original) and the thumbnail (else the view). The preview is
at most 2560 px; previews follow the photo between spaces, through approvals and on delete like
thumbnails do.

## On this day
Matching is on `to_char(taken_at AT TIME ZONE <member tz>, 'MM-DD')` for earlier years only,
ready photos with an EXIF date only (upload dates aren't memories), within what the member can
see, at most 12, newest first. On 28 February of a common year, 29 February photos count too.
