-- Guests (a babysitter, grandparents): Family calendar and lists only, until a date.
ALTER TABLE household_members DROP CONSTRAINT household_members_profile_check;
ALTER TABLE household_members
    ADD CONSTRAINT household_members_profile_check CHECK (profile IN ('adult', 'child', 'guest')),
    ADD COLUMN access_until          DATE,
    -- A child's uploads to Family wait for a guardian.
    ADD COLUMN uploads_need_approval BOOLEAN NOT NULL DEFAULT false;

UPDATE household_members SET uploads_need_approval = true WHERE profile = 'child';

ALTER TABLE invites
    ADD COLUMN profile      TEXT NOT NULL DEFAULT 'adult' CHECK (profile IN ('adult', 'child', 'guest')),
    ADD COLUMN access_until DATE;

-- Set while an item waits in its owner's space for a guardian to share it with the Family.
ALTER TABLE documents ADD COLUMN family_requested_at TIMESTAMPTZ;
ALTER TABLE photos    ADD COLUMN family_requested_at TIMESTAMPTZ;
CREATE INDEX documents_awaiting ON documents (household_id) WHERE family_requested_at IS NOT NULL;
CREATE INDEX photos_awaiting    ON photos (household_id)    WHERE family_requested_at IS NOT NULL;
