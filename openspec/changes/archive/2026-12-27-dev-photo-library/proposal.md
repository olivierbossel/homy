## Why
The development data has some 20 photos: too few to try a long timeline, "Go to date" or the slim bar.

## What Changes
- `pnpm dev:seed` adds about 330 photos of the last four years: trips with albums, walks, home.
- They come from Lorem Picsum (Unsplash licence, like the others) and stay in `dev/.cache/photos`.

## Impact
- Specs: `dev-data`.
- Code: `dev/seed/apps/photo-library.ts`, `dev/seed/lib/pictures.ts`.
