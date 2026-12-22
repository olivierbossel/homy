-- Files on connected storages are now laid out by space first: `<member>/<app>/…`, and
-- `shared/<app>/…` for the Family space. Move the files already there.
INSERT INTO jobs (id, household_id, kind, payload, max_attempts)
SELECT gen_random_uuid(), f.household_id, 'storage.place', jsonb_build_object('file_id', f.id), 200
FROM files f
WHERE f.location_id IS NOT NULL AND f.import_id IS NULL
  AND NOT EXISTS (
      SELECT 1 FROM jobs j WHERE j.kind = 'storage.place' AND j.status = 'queued'
        AND j.payload->>'file_id' = f.id::text
  );
