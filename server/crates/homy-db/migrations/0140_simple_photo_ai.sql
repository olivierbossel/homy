-- Photo features that work without AI: the `simple` source, the default for photo search,
-- descriptions and documents among photos.
ALTER TABLE ai_capabilities DROP CONSTRAINT ai_capabilities_source_check;
ALTER TABLE ai_capabilities ADD CONSTRAINT ai_capabilities_source_check
    CHECK (source IN ('default', 'provider', 'local', 'simple', 'off'));

-- Search by words worked with photo search off; that is now the simple search.
DELETE FROM ai_capabilities WHERE capability = 'photo_search' AND source = 'off';

-- A photo that looks like a document, found without AI: `suggested` until a member answers;
-- `kept` when they said it is a photo.
ALTER TABLE photos ADD COLUMN document_guess TEXT
    CHECK (document_guess IN ('suggested', 'kept'));
CREATE INDEX photos_document_guess ON photos (household_id) WHERE document_guess = 'suggested';

-- Look at the photos already there.
INSERT INTO jobs (id, household_id, kind)
SELECT gen_random_uuid(), h.id, 'photos.analyze' FROM households h
WHERE EXISTS (SELECT 1 FROM photos p WHERE p.household_id = h.id)
  AND NOT EXISTS (SELECT 1 FROM ai_capabilities c
                  WHERE c.household_id = h.id AND c.capability = 'photo_documents');
