-- Photo intelligence: where photos were taken, what they show, who is in them, near-duplicates.

ALTER TABLE photos
    ADD COLUMN lat           DOUBLE PRECISION,
    ADD COLUMN lon           DOUBLE PRECISION,
    ADD COLUMN place_city    TEXT,
    ADD COLUMN place_country TEXT,
    -- Perceptual hash (64 bits): near-duplicates differ in a few bits.
    ADD COLUMN phash         BIGINT,
    -- Image embedding for search by description, and the model that made it.
    ADD COLUMN embedding     vector,
    ADD COLUMN embed_model   TEXT,
    ADD COLUMN caption       TEXT,
    -- `document`, `receipt` or `screenshot` when the photo is one; NULL for a photo.
    ADD COLUMN document_kind TEXT CHECK (document_kind IN ('document', 'receipt', 'screenshot')),
    -- What analysed the photo, by capability (`photo_search` → `local:clip-vit-b-32`), so a new
    -- choice re-analyses it.
    ADD COLUMN analysis      JSONB NOT NULL DEFAULT '{}';

CREATE INDEX photos_place ON photos (household_id, place_country, place_city)
    WHERE place_city IS NOT NULL;

-- Things and animals seen in a photo (labels from a fixed vocabulary).
CREATE TABLE photo_tags (
    photo_id   UUID NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    label      TEXT NOT NULL,
    confidence REAL NOT NULL,
    -- `local` or `provider`.
    source     TEXT NOT NULL,
    PRIMARY KEY (photo_id, label)
);
CREATE INDEX photo_tags_label ON photo_tags (label);

-- People recognised in the household's photos. Unnamed until a member names them.
CREATE TABLE people (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name         TEXT,
    hidden       BOOLEAN NOT NULL DEFAULT false,
    user_id      UUID REFERENCES users(id) ON DELETE SET NULL,
    contact_id   UUID REFERENCES contacts(id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX people_household ON people (household_id);

-- Faces found in photos. Biometric data: made by local models only, deleted with the photo.
CREATE TABLE photo_faces (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    photo_id     UUID NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    person_id    UUID REFERENCES people(id) ON DELETE SET NULL,
    -- The model that found it: only faces of the same model compare.
    model        TEXT NOT NULL,
    -- x, y, width, height as fractions of the upright photo.
    box          REAL[] NOT NULL,
    score        REAL NOT NULL,
    embedding    vector NOT NULL,
    -- A member said this is not a face, or not worth naming.
    hidden       BOOLEAN NOT NULL DEFAULT false
);
CREATE INDEX photo_faces_photo ON photo_faces (photo_id);
CREATE INDEX photo_faces_person ON photo_faces (person_id);
CREATE INDEX photo_faces_household ON photo_faces (household_id, model);

-- Provider calls for photo analysis count in AI usage.
ALTER TABLE ai_usage DROP CONSTRAINT ai_usage_kind_check;
ALTER TABLE ai_usage ADD CONSTRAINT ai_usage_kind_check
    CHECK (kind IN ('chat', 'scan', 'categorize', 'photos'));
