## Sharpness
The variance of the Laplacian, the usual measure, mostly tells how detailed a scene is: a sharp
photo of a lake scores under a blurry one of a forest. Instead, on the photo at 640 pixels, each
32-pixel tile compares the contrast between neighbours to the contrast between the means of four
pixels on either side. A sharp edge keeps both; a blurry one only the second.
- Only the best 5% of the tiles count: a blurry background behind a sharp face is a good photo.
- The worst of four directions decides: camera shake blurs along one only.
- Flat tiles, small images and videos are not judged.

Measured on 1,000 photos of the CUHK blur dataset (each has something sharp in it) and the 20 demo
photos; blur was added to the CUHK ones at 640 pixels:

| | Under the threshold (0.13) |
|---|---|
| As they are | 0 of 1,020 |
| Out of focus, slight (1.5 px) | 75% |
| Out of focus, clear (2 px) | 99% |
| Shaken over 8 px | 76% |
| Shaken over 14 px | 90% |
| Shaken over 30 px | 100% |

A noisy blurry photo can be missed: noise is contrast between neighbours.

## Shots that are almost the same
The hash finds copies (resized, recompressed), not the same scene a second later: it found 0 to 12%
of shots moved or zoomed a little. TinyCLIP gives those a similarity over 0.92 in 90 to 97% of cases
(40 photos), and at most 0.78 to two different photos. Each photo is compared with the one taken just
before it, at most a minute earlier, so the cost grows with the library and not with its square.

It is not the default: people often take several shots on purpose, and grouping them is a matter of
taste. When search uses no model on this server, photos are indexed for this alone.

## People by hand
A person named by hand is a row of `photo_faces` with the model `hand` and no box or embedding, so
search, filters, counts and merging work unchanged. Such rows are never compared with faces and
survive another analysis. When the face model finds the same person on the photo, only the face is
shown. A member who keeps out of face recognition can't be named by hand either.
