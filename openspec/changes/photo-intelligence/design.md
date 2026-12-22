## Context
Part `ai-models` gave each household a choice per capability: faces (local only), image embeddings,
tags, captions and documents, each set to a provider, a local model or off. Photos are stored with a
thumbnail and, for HEIC and videos, a preview image. This change uses those choices.

## Goals / Non-Goals
- Goals: analyse photos with whatever the owner chose, find them by person, place, event and
  content, and keep face data under the owner's control.
- Non-Goals: map tiles (places are a list), renaming events (an event becomes an album, which can
  be renamed), splitting a person by hand except one face at a time.

## Decisions
- **One job per photo** (`photo.analyze`), queued after processing. A plan is read once per job:
  the capabilities that are on, each with a signature (`local:<model>` or
  `provider:<name>:<model>`). `photos.analysis` stores the signatures it ran with, so a photo is
  analysed when `analysis @> plan`. Changing a choice or finishing a model download queues
  `photos.analyze`, which takes 20 unanalysed photos at a time and queues itself again. A new
  backfill is queued unless one is waiting; one already running may have read the old choices.
- **Errors**: if a model or provider is not available, the photo is still marked analysed with that
  signature and the error is logged, so a broken provider doesn't hold back the queue. "Analyse
  missing photos" in Settings clears nothing; it queues a backfill.
- **One provider call**: tags, caption and document kind from the same provider go in one request
  with a JSON schema. Tags are limited to a fixed vocabulary of 61 labels with English and French
  names, so search in either language finds them.
- **Local CLIP**: the image embedding is stored on the photo (pgvector). Tags and documents with
  CLIP compare the image with prompt embeddings (cached in memory): top 3 tags above 0.2 after a
  softmax, and a document kind when it takes 60 % of the document prompts.
- **People**: each new face looks for the 5 nearest faces of the same model on other photos. Below
  a cosine distance of 0.5 it joins the nearest one's person, or makes a new person for both. Faces
  of a household are grouped one photo at a time, under a transaction-scoped advisory lock, so two
  photos analysed at once can't each make a person for the same face. This is a heuristic; members
  fix it by merging people or taking a face out.
- **Places offline**: GeoNames cities of 1,000+ people, without city districts (PPLX…), in a 1°
  grid; the nearest within 50 km names the photo. EXIF GPS for photos, ISO 6709 tags for videos.
- **Events**: computed when asked, not stored: photos sorted by date, split at gaps over 8 hours,
  kept with 3 photos or more; named by the most common place.
- **Search**: lexical matches (file name, caption, place, tag labels in both languages, person
  name) always count; with a CLIP model chosen, photos close to the query's text embedding count
  too, if they are within 0.06 of the best match and above 0.2.
- **Duplicates**: 64-bit pHash; candidates found by five 13-bit buckets, grouped with union-find
  at a Hamming distance of 4 or less. The best is the largest, then the newest.
- **Visibility**: every query goes through `Viewer` and space visibility; a person's photo count and
  cover use only photos the viewer can see.
- **Privacy**: faces only with local models; deleting a photo cascades to its faces and tags; the
  owner can delete all faces and people.

## Risks / Trade-offs
- Face grouping by nearest neighbour can chain two people together; merging and "Not this person"
  are the remedy.
- A provider that ignores the schema produces no tags; the photo is still marked analysed.
- `places.tsv.gz` adds about 3 MB to the server binary's data.
