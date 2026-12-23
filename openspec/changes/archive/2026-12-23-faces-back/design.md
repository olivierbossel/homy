## Decisions
- Only faces like the member's signature are added, straight to their person: re-running the whole
  face analysis would recreate every face and could move other people's.
- A face already stored at the same place in the photo (boxes overlapping more than half) isn't
  added twice, so running the job again changes nothing.
- The photos are read 20 at a time, in id order, each batch queueing the next one.
- The signature stays on the person until the job ends, then it is deleted. A member who keeps out
  again before the end stops the job, and their signature stays.
- Keeping no list of the photos a member was dropped from: while they are out, nothing records where
  they appear.
