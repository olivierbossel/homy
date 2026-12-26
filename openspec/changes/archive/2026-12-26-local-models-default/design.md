## Which small model
Measured on 477 labelled COCO photos (230 for the larger TinyCLIPs), 58 ordinary pictures and 8
documents, with Homy's own preparation and rules:

| Model | Size | Tags right | Animals right / found | Documents found / false |
|---|---|---|---|---|
| CLIP ViT-B/32 (tag share 0.2) | 606 MB | 81% | 96% / 91% | 8 of 8 / 33 of 58 |
| TinyCLIP 8M/16, 8-bit (0.3) | 24 MB | 79% | 90% / 82% | 8 of 8 / 0 of 58 |
| TinyCLIP 40M/32, 8-bit (0.3) | 86 MB | 77% | 86% / 89% | 8 of 8 / 0 of 58 |
| TinyCLIP 39M/16, 8-bit (0.3) | 85 MB | 82% | 95% / 93% | 8 of 8 / 11 of 58 |

The 8M model is the default: 25 times smaller, 1 false document in 230 real photos, and it puts the
right photo in the first five for 97 of 100 captions. CLIP stays for better animal names.
Similarity scales differ, so `tag_min` and `search_min` are per model in the catalog.

## Defaults are not stored
A household without a choice has no row; the default is worked out from the catalog, so a better
default reaches everyone who never chose. What is used now falls back while the model is missing.

## Deleting
`ai_models.status = 'removed'` remembers the admin's decision, so a restart doesn't undo it.

## Not covered
The assistant, document search by meaning and photo descriptions have no model that runs inside
the server; Ollama stays the local way for them.
