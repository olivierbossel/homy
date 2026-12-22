## Why
A family library grows by thousands of photos a year, and the only way to find one is to scroll the
timeline. Members want to find photos the way they remember them: a person, a place, a trip, or
what is in the picture ("the dog on the beach"). The owner already picks which AI does what (part
`ai-models`); this change makes Photos use those choices.

## What Changes
- **Analysis**: every photo, and every video's poster, is analysed in the background as it arrives,
  and again in batches when the owner changes a choice. Results:
  - a perceptual hash;
  - an image embedding for search, from a local CLIP model;
  - tags (things and animals), a caption and a document kind (document, receipt, screenshot), from
    local CLIP or a provider;
  - faces, from a local face model only.
- **People**: faces are grouped into people as they are found. Members name people, hide them,
  merge two, take a face out of a person, and link a person to a member or a contact. The owner can
  delete all face data.
- **Places**: the GPS position in photos and videos is named offline (town and country) from a
  bundled GeoNames list.
- **Events**: photos taken close together (gaps under 8 hours, at least 3 photos) are an event,
  named by its place and dates; an event can become an album.
- **Search**: one search box over captions, tags (English and French), places, people and file
  names, plus image similarity when a CLIP model is chosen; filters for person, place, dates, kind
  and album.
- **Duplicates**: near-identical photos are grouped; members keep the best and delete the others.
- **Smart sorting**: a phone photo that analysis finds to be a document or a receipt goes to the
  Inbox, as the device's smart sorting says.
- **Assistant**: a `search_photos` tool.
- **UI**: Photos gets a search box and People, Places, Events and Duplicates views; the lightbox
  shows the caption, place, people and tags. Settings → AI shows analysis progress.

## Capabilities
### New Capabilities
None.

### Modified Capabilities
- `photos`: analysis, people, places, events, search and duplicates.
- `photo-sync`: smart sorting uses the analysis.
- `assistant`: the photo search tool.
- `ai`: photo analysis progress and face data deletion in Settings → AI.

## Impact
- Migration `0033_photo_intelligence`: new photo columns, `photo_tags`, `people`, `photo_faces`.
- `homy-core`: `apps/photos/{analysis,people,explore,vocabulary,smart_sort}.rs`, `places.rs` and
  `data/places.tsv.gz` (about 3 MB); video probing reads the GPS position.
- `homy-models`: CLIP and face pipelines.
- API: `/photos/search`, `/photos/people`, `/photos/faces`, `/photos/places`, `/photos/events`,
  `/photos/duplicates`, `/photos/analysis`.
- Client: new hooks and strings in `packages/core`, `apps/photos/insights.tsx`.
