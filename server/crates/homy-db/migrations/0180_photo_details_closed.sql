-- The photo viewer opens without its details. They were open by default before, and saving any
-- Photos preference kept that along with it: let the new default apply. A member who wants the
-- details open turns them on again in the Photos preferences.
UPDATE app_settings SET settings = settings - 'details'
 WHERE app = 'photos' AND user_id IS NOT NULL AND settings->'details' = 'true'::jsonb;
