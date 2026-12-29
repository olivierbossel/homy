## Why
A member can't share an album with someone outside the household from Photos. The only links are made in
Files, which doesn't list albums, and they show an album as a list of files: photos that are in several
albums are missing, HEIC photos don't open in most browsers, and visitors can't send their own pictures.

## What Changes
- An album's menu offers **Share link…**: how long the link works, a password, downloads, removing the
  location (off by default) and letting visitors add photos (off by default). The window says how much
  the link shows. A link can be changed without a new address.
- A visitor sees a gallery: sub-albums, photos by month, and a full-screen viewer for photos and videos,
  with downloads when the link allows them.
- Photos sent by visitors wait until someone who can edit the album accepts them, in the album or on Today.
- Password tries on a link are limited.

## Impact
- Specs: `photos`, `files`.
- Database: two columns on `file_shares`, and a table for the photos that wait.
- API: album routes under `/api/s/{token}`, `PATCH /api/files/shares/{id}`, visitors' photos. A link to an
  album no longer answers on the path routes (`tree`, `content`, `thumbnail`).
- Links already made to albums now open the gallery.
