## Why
Opening an album leaves the address at `/photos`: going back, reloading or keeping a bookmark leads to all
photos, and the member has to look for the album again.

## What Changes
- The address names the open album (`/photos/<id>`). Back and forward go from album to album.
- The address of an album that is gone, or not shared with the member, leads to all photos and says so.

## Impact
- Specs: `photos`. App only; links with `?album=<id>` move to the new address.
