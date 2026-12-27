## Decisions
- **Place, not looks.** Embeddings of two models don't compare, boxes do. Faces are matched one to one, best
  overlap first, from an intersection over union of 0.4. On 250 public photos (LFW), buffalo_l found 282 of
  buffalo_s's 283 faces at that threshold; the median overlap was 0.95.
- **A signature per model** (`people_signatures`), instead of one on the person. While the current model has
  seen fewer than 10 faces of someone who keeps out, their other models read the photo too, and each face
  they point out is averaged into the current model's signature. This costs a second reading per photo, only
  in households where someone keeps out and only until then.
- **Doubt drops the face.** With no model that can tell, a new face is kept only when it replaces a face
  already there or is close to someone known. Those photos are not read again if the model comes back.
- **Waiting faces.** While people are still on photos the new model hasn't read, a new face close to nobody
  is marked `waiting` and grouped when the library is done. Otherwise the newest photos, read first, would
  make a second, unnamed person of someone Homy knows.
- **`unassigned`** records "no one known", which used to look like a face not grouped yet. Faces taken off
  before this change can't be told apart and may be grouped again.

## Alternatives
- Refusing a change of model while someone keeps out: safe, but the owner is stuck with the weaker model.
- Refusing to delete a model signatures depend on: an admin could never free it if the member is in no photo.
