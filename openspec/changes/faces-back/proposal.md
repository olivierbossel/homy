## Why
A member who kept out of face recognition and then lets it back in wasn't found again: their faces
were deleted when they kept out, and faces like theirs found meanwhile were dropped. They had to
wait for new photos.

## What Changes
- Letting face recognition back in queues a background job (`photos.faces_back`, shown on the
  Activity page) that reads again the photos analysed with the face model and adds the faces like
  the member's signature to their person. Other faces don't move.
- The signature kept while they were out is deleted once the job ends.

## Impact
- Server: `photos/analysis.rs` (`faces_back_batch`), `photos/preferences.rs`, `activity.rs`,
  `worker.rs`. Client: the job's label (EN/FR).
- Tests: `tests/photo_insights.rs`, e2e `photo-faces-back.spec.ts`.
