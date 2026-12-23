## Why
Each member uses Photos differently: some want big thumbnails grouped by year, some don't want
their faces recognised, some want to hear about new family photos. Today everything is the same
for everyone, and the only per-member choice is the general default space.

## What Changes
- Member preferences for Photos, stored with `app_settings::member` and edited in a "For me" tab of
  the Photos settings sheet (the household settings move to a "Household" tab):
  - display: thumbnail size, grouping by day, month or year, oldest first, the view it opens on,
    hiding screenshots and documents, showing details in the viewer;
  - media: when Live Photos move, videos with sound, download as original or compatible, and a
    new slideshow (seconds per photo, videos or not);
  - uploads: my default space (over the household's) and my default album;
  - me: "this is me" (one person per member) and "keep me out of face recognition";
  - memories: On this day on Today and in the digest, a digest line for new Family photos, hidden
    people left out of On this day and event covers.
- `GET`/`PUT /photos/preferences`, `PUT /photos/me`; `GET /photos` takes `oldest_first` and
  `hide_documents`; `GET /photos/{id}/file` takes `compatible`.
- The web upload now uses the server's effective upload space, so the household's Photos default
  applies to the app too.

## Impact
- Migration `0037_photo_preferences` (people: `opted_out`, `signature`, one person per member).
- `homy-core`: photos `preferences`, people recognition and linking, list order and filter,
  On this day, events covers, compatible rendition, digests.
- App: Photos page (grid, sections, slideshow, viewer), settings sheet, Today card.
