## Why
Places and Events were the last Photos views without a context menu. Making an album from an event
took two steps (open it, then "Make an album"), and places had no way to do it at all.

## What Changes
- A place or an event card opens a context menu (right click or long press) with Open and
  "Make an album", which makes an album of its photos and opens it.
- A core hook, `useAlbumFromSearch`, makes an album from a photo search.

## Impact
- Client only: `packages/core/src/apps/photos.ts`, `apps/photos/insights.tsx`, `apps/photos/page.tsx`.
- e2e: `context-menus.spec.ts`.
