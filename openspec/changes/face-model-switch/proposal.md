## Why
Faces only compare with faces of the same model. Changing the face model deleted every face and found new ones:
people lost their names, members' corrections were gone, and members who keep out of face recognition were
found again, because what Homy keeps to leave them out only works with the former model.

## What Changes
- A face found by the new model at the same place on the photo as a known one keeps its person, and stays
  hidden or no one's when a member said so. A named person the new model doesn't find stays on the photo.
- Photos added while the library is read again wait for the people Homy knows, instead of making new ones.
- Members who keep out stay out, both ways: the former model points them out until the new one knows them.
  When the former model is no longer on the server, a face that may be theirs is not kept.
- Keeping out also deletes the faces of no one yet that are like theirs.

## Impact
- `photos/analysis.rs`, `people.rs`, `preferences.rs`, new `signatures.rs`; migration `0162_face_signatures.sql`.
- Self-hosting guide.
