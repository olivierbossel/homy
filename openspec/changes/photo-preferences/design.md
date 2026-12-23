## Storage
Preferences are a `PhotoPreferences` document per member in `app_settings` (missing fields take
their defaults). Who a member is stays on `people.user_id`, now unique per household and member.

## Keeping out of face recognition
Deleting a member's faces alone would let their next photo make a new unnamed person. So keeping
out averages their faces (of the model used most) into one signature on their person, deletes the
faces, and hides the person. Recognition first compares a new face with the household's opted-out
signatures and drops it when it is as close as the same-person threshold. The person stays linked
to the member, is never listed, and can't be linked to anyone else meanwhile. Letting them back in
clears the signature; photos already analysed are not analysed again.

## Upload space
`upload_space` = the member's Photos choice, else their general default space, else the
household's Photos default. The app used to send its general default with every upload, which
ignored the household's Photos default; it now sends `upload_space`.

## Ordering and filters
Oldest first and hiding documents are query parameters of the timeline, so they work past the
first page. Grouping and grid size are client-side.

## Hidden people
On this day leaves out photos with a visible face of a hidden person. Event covers are picked
among the event's other photos (an event of only hidden people has no cover).

## Downloads
A compatible download is the JPEG preview of a HEIC photo or the H.264 copy of a converted video,
else the original; its name takes the extension of its type.
