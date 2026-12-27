## Why
Photos asked for its 500 newest photos once and never loaded the others: an older photo couldn't be reached
by scrolling. A family's library has thousands.

## What Changes
- The timeline shows every photo. It takes its full height at once and loads and renders only the part on
  screen.
- The month in the bar, and "Go to date" in Options, open the list of months with photos to go straight to one.
- The viewer and the slideshow go through the whole timeline. A link opens a photo of any age.
- New route `GET /api/photos/sections`: the days, months or years of a timeline with their sizes.

## Impact
- Specs: `photos`.
- Code: `homy-core/src/apps/photos/mod.rs`, `packages/core/src/apps/photo-timeline.ts`,
  `apps/homy/src/apps/photos/timeline.tsx`.
