## Why
Homy finds copies of the same picture, but not the blurry photos a phone library is full of, nor the
near-identical shots people take in a row. And without a face model, nobody can say who is in a
photo.

## What Changes
- Homy measures how sharp each photo is, without AI. Photos where nothing is sharp wait in
  Photos → Blurry until a member keeps or deletes each. Homy never deletes one by itself.
- "Duplicates and blurry photos" becomes an AI setting: without AI (the default) or with the model
  on this server that understands photos, which also groups shots taken within a minute that are
  almost the same. There is no online choice.
- Members say who is in a photo by hand, from the photo or its context menu. Faces gain the choice
  "Without AI".
- Libraries already there are measured in the background after the update.

## Impact
- Specs: `ai`, `photos`.
- Code: `homy-models/src/vision.rs`, `homy-core/src/ai.rs`, `apps/photos/{analysis,explore,people}.rs`,
  the photo routes, the Photos page and the AI settings.
- Migration 0152: `photos.sharpness`, `photos.sharpness_kept`, people without a face box, faces
  without AI.
