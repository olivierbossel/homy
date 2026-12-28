## Why
Until a photo is loaded, the grid shows gray boxes and an open photo shows a spinner. On a slow connection a timeline says nothing for seconds.

## What Changes
- Each photo has a ThumbHash, about 25 bytes with its colors and shape, made with its thumbnail and sent with the photo in every list.
- Apps show it as a blur in the photo's place; the photo fades in over it once loaded. In the grid, the viewer, the slideshow, album covers, places, events, Today and the palette.
- Photos added before get theirs in the background when the server starts.

## Impact
- Specs: `photos`.
- Code: `homy-core/src/apps/photos/blur.rs`, migration 0177, `components/photo-picture.tsx`.
- New dependencies: `thumbhash` (crate and npm package, both small and without dependencies).
