## Why
Tags and faces did nothing until an admin found and downloaded a model, and the only model for
things and animals took 606 MB. Homy should do everything it can on its own server from the first
start, and each choice should show the models that suit it.

## What Changes
- A small model, TinyCLIP ViT-8M/16 (24 MB, MIT), for photo search, things and animals, and
  documents among photos.
- Each kind of local model has a default. The server downloads the defaults by itself when it
  starts (about 135 MB), tries again while it can't, and never brings back one the admin deleted.
  `HOMY_MODEL_AUTO_DOWNLOAD=off` turns this off.
- Households use the default local model for photo search, tags, documents, faces and text in
  scans until they choose otherwise. Until it is there, the simple way (or, for scans, the server's
  provider) stands in.
- The choices list every model that suits a use, with its download size; an installation admin
  downloads one by picking it.

## Impact
- Specs: `ai`, `instance`, `photos`.
- Code: `homy-models` (catalog, CLIP runner), `homy-core/src/{ai,models}.rs`, photos search and
  analysis, `apps/homy/src/routes/settings-ai.tsx`.
- Migration `0141_local_models_default.sql`.
- Households that never chose now find faces (non-commercial license, on the server only) and read
  scans with the local model. Explicit choices, off included, are kept.
