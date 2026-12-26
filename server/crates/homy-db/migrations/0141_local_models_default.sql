-- Local models a household uses until it chooses otherwise are downloaded by themselves. One the
-- admin deletes stays deleted: `removed` keeps it from coming back at the next start.
ALTER TABLE ai_models DROP CONSTRAINT ai_models_status_check;
ALTER TABLE ai_models ADD CONSTRAINT ai_models_status_check
    CHECK (status IN ('downloading', 'ready', 'failed', 'removed'));

-- Photos already there are looked at with the new defaults whose model is already downloaded.
INSERT INTO jobs (id, household_id, kind)
SELECT gen_random_uuid(), h.id, 'photos.analyze' FROM households h
WHERE EXISTS (SELECT 1 FROM photos p WHERE p.household_id = h.id)
  AND NOT EXISTS (SELECT 1 FROM jobs j WHERE j.household_id = h.id
                    AND j.kind = 'photos.analyze' AND j.status = 'queued');
