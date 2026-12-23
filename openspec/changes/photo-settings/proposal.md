## Why
The owner can only turn photo features off indirectly, by choosing "Off" for a capability in
Settings → AI, and can't tune events, duplicates, who manages people, the default space or video
conversion. Other apps will need settings too.

## What Changes
- A generic `app_settings` table: one JSON document per household and app, and optionally per
  member, read through a typed struct with defaults and validation (`AppSettings` trait).
- Photos settings for the whole household: a main analysis switch; people, things and animals,
  descriptions, search by content; places, events (minimum photos, maximum gap), duplicate
  suggestions, documents to the Inbox; who manages people, the default space, the default album
  nesting, video conversion.
- `GET /photos/settings` for every member, `PUT /photos/settings` for the owner and admins.
- A settings sheet in the Photos header (read-only for others), a link from Settings → Apps
  (`AppManifest.settings`), and "Off in Photos settings" next to a capability in Settings → AI.

## Impact
- Migration `0036_app_settings`.
- `homy-core`: `app_settings`, `apps/photos/settings`, analysis plan, places, events, duplicates,
  smart sorting, default space, video conversion.
- `homy-api`: photo insight routes and the people permission check.
- App: Photos page, albums dialog, insights, Settings → Apps and AI.
