## Why
Of 600 pairs of photos of one person, InsightFace buffalo_l recognised 565 and the default, buffalo_s, 507.
The owner chose the better one as the default, for 175 MB more on a new server.

## What Changes
- buffalo_l is the default for faces; default models take about 700 MB instead of 520 MB.
- Households with face data keep buffalo_s, as their own choice: faces are only compared with faces of the
  same model, so a change would lose who people are and find again the members who keep out.
- Where an admin deleted buffalo_s, buffalo_l doesn't come by itself.

## Impact
- `homy-models/src/catalog.json`, migration `0161_faces_default.sql`, advice in EN and FR, self-hosting guide.
- Existing servers download buffalo_l too, for households without faces and new ones.
