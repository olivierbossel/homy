## Why
Members want their phone's photos backed up to Homy on their own, filed where they belong, and
their phone freed up once the photos are safe. The phone apps (next change) need a server API made
for this: large files over flaky mobile networks, knowing what is already on Homy, and the rules of
each phone folder.

## What Changes
- **Resumable uploads** (`/uploads`): open with size and SHA-256, send chunks at the server's
  offset, resume after a drop; unfinished uploads expire after 24 hours.
- **Devices** (`/devices`, part of Photos): a member registers each phone, with its backup
  settings (Wi-Fi only, charging only, edited versions, smart sorting, videos) and the progress it
  reports. Devices are private to their member; guests have none.
- **Folder rules**: each phone folder goes to an album or the timeline, in a space, with an
  optional date pattern (`%year/%month`).
- **Asset map**: Homy records which phone assets it holds. A check says, for a batch, what is
  backed up, a duplicate of a photo already in Homy, changed, deleted on Homy, or new.
- **Taking an asset**: a complete upload becomes a photo filed by its folder's rule, a Live
  Photo's video joined to its still, a screenshot in a private Screenshots album, or a photo of a
  document in the Inbox.
- **Free up space**: the list of phone assets whose every version is stored on Homy, and a way
  for the phone to forget the ones it freed.
- **Settings → Phone backup** lists the member's phones with their state, and forgets one.

## Impact
- Migration `0031_photo_sync.sql`: `devices`, `device_folders`, `device_assets`, `uploads`.
- `homy-core`: `uploads.rs`, `apps/photos/devices.rs`. `homy-api`: `routes/uploads.rs`,
  `routes/apps/devices.rs`; the storage schedule throws away expired uploads.
- Client: `packages/core/src/apps/devices.ts`, `apps/homy/src/routes/settings-devices.tsx`.
