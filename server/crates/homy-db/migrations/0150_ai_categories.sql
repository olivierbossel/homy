-- AI settings by category: one for what photos show (it was search, tags and documents), and
-- reading documents and sorting transactions apart from the assistant.
ALTER TABLE ai_capabilities DROP CONSTRAINT ai_capabilities_capability_check;

-- A model of the provider to use for this capability instead of the provider's own.
ALTER TABLE ai_capabilities ADD COLUMN provider_model TEXT
    CHECK (provider_model IS NULL OR source = 'provider');

-- The assistant's choice also covered reading and sorting. Without AI, both have their rules.
INSERT INTO ai_capabilities (household_id, capability, source, provider_id)
SELECT household_id, c, CASE source WHEN 'off' THEN 'simple' ELSE source END, provider_id
FROM ai_capabilities, unnest(ARRAY['document_reading', 'sorting']) AS c
WHERE capability = 'chat';
-- Search by words is always there.
UPDATE ai_capabilities SET source = 'simple' WHERE capability = 'embeddings' AND source = 'off';
-- A provider chosen for the text in scans was not used: the assistant's read them, as what reads
-- documents still does. Nothing goes to another provider than before.
UPDATE ai_capabilities SET source = 'simple', provider_id = NULL
WHERE capability = 'document_text' AND source IN ('default', 'provider');

-- The parts of photo analysis a household had turned off become switches in its Photos settings.
CREATE TEMP TABLE vision AS
SELECT household_id,
       bool_or(capability = 'photo_tags' AND source = 'off') AS tags_off,
       bool_or(capability = 'photo_documents' AND source = 'off') AS documents_off,
       bool_or(capability = 'photo_search' AND source IN ('off', 'simple')) AS search_off,
       count(*) FILTER (WHERE source = 'off') = 3 AS all_off,
       count(*) FILTER (WHERE source IN ('off', 'simple')) = 3 AS no_ai
FROM ai_capabilities
WHERE capability IN ('photo_tags', 'photo_search', 'photo_documents')
GROUP BY household_id;

INSERT INTO app_settings (household_id, app, user_id, settings)
SELECT household_id, 'photos', NULL,
       CASE WHEN tags_off THEN '{"tags": false}'::jsonb ELSE '{}'::jsonb END
       || CASE WHEN documents_off THEN '{"documents": false}'::jsonb ELSE '{}'::jsonb END
       || CASE WHEN search_off THEN '{"content_search": false}'::jsonb ELSE '{}'::jsonb END
FROM vision
WHERE NOT no_ai AND (tags_off OR documents_off OR search_off)
ON CONFLICT (household_id, app, coalesce(user_id, '00000000-0000-0000-0000-000000000000'))
DO UPDATE SET settings = app_settings.settings || EXCLUDED.settings, updated_at = now();

-- What did the tags does it all, else what did the search, else the documents.
INSERT INTO ai_capabilities (household_id, capability, source, provider_id, model_id)
SELECT DISTINCT ON (household_id) household_id, 'photo_vision', source, provider_id, model_id
FROM ai_capabilities
WHERE capability IN ('photo_tags', 'photo_search', 'photo_documents')
  AND source IN ('local', 'provider')
ORDER BY household_id, array_position(ARRAY['photo_tags', 'photo_search', 'photo_documents'], capability);
INSERT INTO ai_capabilities (household_id, capability, source)
SELECT household_id, 'photo_vision', CASE WHEN all_off THEN 'off' ELSE 'simple' END
FROM vision WHERE no_ai;

DELETE FROM ai_capabilities WHERE capability IN ('photo_tags', 'photo_search', 'photo_documents');
DROP TABLE vision;

-- `photo_quality`, `voice` and `translation` are not used yet.
ALTER TABLE ai_capabilities ADD CONSTRAINT ai_capabilities_capability_check CHECK (capability IN
    ('photo_vision', 'faces', 'photo_captions', 'photo_quality', 'document_text',
     'document_reading', 'embeddings', 'sorting', 'chat', 'voice', 'translation'));
