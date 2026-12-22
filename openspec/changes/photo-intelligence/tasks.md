## 1. Data
- [x] 1.1 Migration `0033_photo_intelligence`: photo columns, `photo_tags`, `people`, `photo_faces`
- [x] 1.2 GeoNames places list and offline lookup (`places.rs`), GPS from EXIF and video tags

## 2. Analysis
- [x] 2.1 CLIP and face pipelines in `homy-models`; fake face models for tests
- [x] 2.2 Analysis job and backfill, plan signatures, provider description in one call
- [x] 2.3 Tag vocabulary in English and French
- [x] 2.4 People grouping under a household lock; naming, merging, faces, deleting face data
- [x] 2.5 Smart sorting of analysed phone documents and receipts

## 3. Finding photos
- [x] 3.1 Search, places, events, duplicates, photo details
- [x] 3.2 Routes and OpenAPI; `search_photos` assistant tool

## 4. App
- [x] 4.1 Hooks and strings (EN/FR)
- [x] 4.2 Search box, People/Places/Events/Duplicates views, lightbox details
- [x] 4.3 Photo analysis in Settings → AI

## 5. Tests and docs
- [x] 5.1 Unit tests (places, vocabulary, events, duplicates, EXIF GPS, ISO 6709)
- [x] 5.2 Integration tests (`tests/photo_insights.rs`)
- [x] 5.3 e2e (`e2e/tests/photo-insights.spec.ts`)
- [x] 5.4 Self-hosting docs: privacy, analysis, places attribution
