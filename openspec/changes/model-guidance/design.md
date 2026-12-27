## Ratings come from counts
The catalog stores what was right out of what was tried; the words are worked out in the client: Excellent from
90%, Good from 75%, Fair from 60%, else Weak. The steps are wide because the tests are small.
Results known only as percentages are stored out of 100. Language models and photo models: the figures of
`local-language-models`, `translation` and `local-models-default`.

## Face models
1,200 pairs of Labeled Faces in the Wild (every fifth of its 6,000, half of them of one person), with
Homy's rule: cosine distance under 0.5.

| | Same person recognised | Two people kept apart |
|---|---|---|
| buffalo_s (default) | 507 of 600 | 600 of 600 |
| buffalo_l | 565 of 600 | 600 of 600 |

On all 6,000 pairs buffalo_s got 2,527 of 3,000 (84%, the same as the sample) and 3,000 of 3,000. These are pairs: in
a library, other photos of a person help too. Press photos of adults, mostly; children were not tested. Speed was
not measured, as the machine was busy: buffalo_l was clearly slower. The default stays: buffalo_l would add 175 MB to
what every server downloads by itself. `face_models_compared` in `homy-models` repeats it.

## Not scored
PaddleOCR, E5 and Whisper are alone at their job. Photo descriptions, and duplicates, have no score.
Translation was scored for Gemma 4 E4B and Qwen3.5 4B only.

## Escape above the picker
Radix learns a moment late that a second dialog is on top, so the picker holds whether the comparison is
open, and closes that one first.
