## Why
A photo that is crooked, too dark or shows too much has to leave Homy to be fixed. Edits must not cost the
original, nor let a member change someone else's photos.

## What Changes
- Pictures in Files, Documents and Photos get an editor: crop, straighten, turn, mirror, brightness, contrast
  and color. It saves in place, with versions, or as a copy.
- In Photos only the member who added a photo edits it, and only they see its versions.
- A Live Photo is only edited as a copy, without its motion.
- A photo that comes back from the Trash still belongs to the member who added it.

## Impact
- Specs: `photos`, `files`, `documents`.
- Code: `homy-core/src/image_edit.rs`, `files_edit.rs`, `apps/photos/mod.rs`; the `picture` routes of files,
  documents and photos, and the version routes of photos; `packages/core/src/image-edit.ts`;
  `apps/homy/src/components/editor/picture-editor.tsx`.
- Uses the versions of `edit-text-files`.
