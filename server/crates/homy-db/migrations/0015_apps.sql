-- Household apps: which ones the owner turned off, and whether they chose yet.
-- Storing what is off means apps added later start enabled for existing households.
ALTER TABLE households
    ADD COLUMN disabled_apps   TEXT[]  NOT NULL DEFAULT '{}',
    ADD COLUMN apps_setup_done BOOLEAN NOT NULL DEFAULT false;

-- Households that already exist keep every app and skip the first-run picker.
UPDATE households SET apps_setup_done = true;
