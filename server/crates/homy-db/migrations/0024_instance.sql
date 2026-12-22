-- The installation's admins and settings.
ALTER TABLE users ADD COLUMN is_admin BOOLEAN NOT NULL DEFAULT false;
UPDATE users SET is_admin = true
 WHERE id = (SELECT id FROM users ORDER BY created_at, id LIMIT 1);

CREATE TABLE instance_settings (
    id                 BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    -- NULL follows HOMY_ALLOW_SIGNUP.
    signup             TEXT CHECK (signup IN ('open', 'invite_only')),
    household_creation TEXT NOT NULL DEFAULT 'anyone' CHECK (household_creation IN ('anyone', 'admins'))
);
INSERT INTO instance_settings DEFAULT VALUES;
