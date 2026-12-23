-- Calendars: every event belongs to one. A calendar is the Family's (owner_id NULL) or a member's.
CREATE TABLE calendars (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_id UUID REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    color TEXT NOT NULL DEFAULT 'violet',
    source TEXT NOT NULL DEFAULT 'local'
        CHECK (source IN ('local', 'caldav', 'google', 'microsoft', 'ics')),
    agent_access TEXT NOT NULL DEFAULT 'read' CHECK (agent_access IN ('none', 'read', 'write')),
    is_default BOOLEAN NOT NULL DEFAULT false,
    position INT NOT NULL DEFAULT 0,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX calendars_household ON calendars (household_id, owner_id);
-- One default calendar per space.
CREATE UNIQUE INDEX calendars_one_default ON calendars
    (household_id, coalesce(owner_id, '00000000-0000-0000-0000-000000000000'::uuid))
    WHERE is_default;
CREATE TRIGGER calendars_updated BEFORE UPDATE ON calendars FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Calendars a member hides from their own view.
CREATE TABLE calendar_hidden (
    calendar_id UUID NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (calendar_id, user_id)
);

-- Defaults for existing events. Assistants could already add events, so they keep write access.
INSERT INTO calendars (id, household_id, owner_id, name, agent_access, is_default)
SELECT gen_random_uuid(), h.id, NULL, 'Family', 'write', true FROM households h;
INSERT INTO calendars (id, household_id, owner_id, name, agent_access, is_default)
SELECT gen_random_uuid(), e.household_id, e.owner_id, 'Personal', 'write', true
FROM (SELECT DISTINCT household_id, owner_id FROM events WHERE owner_id IS NOT NULL) e;

ALTER TABLE events ADD COLUMN calendar_id UUID REFERENCES calendars(id) ON DELETE CASCADE;
UPDATE events e SET calendar_id = c.id FROM calendars c
WHERE c.household_id = e.household_id AND c.is_default
  AND c.owner_id IS NOT DISTINCT FROM e.owner_id;
ALTER TABLE events ALTER COLUMN calendar_id SET NOT NULL;

-- CalDAV clients address events within a calendar.
DROP INDEX events_household_uid;
CREATE UNIQUE INDEX events_calendar_uid ON events (calendar_id, uid);
CREATE INDEX events_calendar ON events (calendar_id);
