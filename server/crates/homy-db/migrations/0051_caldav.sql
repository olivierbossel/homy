-- CalDAV: events keep what clients send, changed occurrences are child rows, every change is
-- logged for sync, and events carry reminders.
ALTER TABLE events
    ADD COLUMN parent_id UUID REFERENCES events(id) ON DELETE CASCADE,
    ADD COLUMN recurrence_id TIMESTAMPTZ,
    ADD COLUMN dav_name TEXT,
    ADD COLUMN ics TEXT,
    ADD COLUMN ics_tz TEXT,
    ADD COLUMN reminders INT[] NOT NULL DEFAULT '{}';
UPDATE events SET dav_name = id::text || '.ics';
ALTER TABLE events ALTER COLUMN dav_name SET NOT NULL;
ALTER TABLE events ADD CONSTRAINT events_child_has_recurrence
    CHECK ((parent_id IS NULL) = (recurrence_id IS NULL));

-- A child shares its series' UID and name.
DROP INDEX events_calendar_uid;
CREATE UNIQUE INDEX events_calendar_uid ON events (calendar_id, uid) WHERE parent_id IS NULL;
CREATE UNIQUE INDEX events_calendar_name ON events (calendar_id, dav_name) WHERE parent_id IS NULL;
CREATE UNIQUE INDEX events_override ON events (parent_id, recurrence_id) WHERE parent_id IS NOT NULL;

ALTER TABLE calendars ADD COLUMN default_reminders INT[] NOT NULL DEFAULT '{}';

-- What changed in each calendar, for sync tokens and ETags. No foreign key: rows of a deleted
-- calendar are logged while it goes, and are removed with it by `calendars::delete`.
CREATE TABLE calendar_changes (
    seq BIGSERIAL PRIMARY KEY,
    calendar_id UUID NOT NULL,
    dav_name TEXT NOT NULL,
    changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX calendar_changes_name ON calendar_changes (calendar_id, dav_name, seq);
CREATE INDEX calendar_changes_seq ON calendar_changes (calendar_id, seq);

-- Existing events start with an ETag.
INSERT INTO calendar_changes (calendar_id, dav_name)
SELECT calendar_id, dav_name FROM events ORDER BY created_at;

CREATE FUNCTION log_event_change() RETURNS trigger AS $$
BEGIN
    IF TG_OP IN ('UPDATE', 'DELETE') THEN
        INSERT INTO calendar_changes (calendar_id, dav_name) VALUES (OLD.calendar_id, OLD.dav_name);
    END IF;
    IF TG_OP IN ('INSERT', 'UPDATE') AND (TG_OP = 'INSERT' OR NEW.calendar_id <> OLD.calendar_id
            OR NEW.dav_name <> OLD.dav_name) THEN
        INSERT INTO calendar_changes (calendar_id, dav_name) VALUES (NEW.calendar_id, NEW.dav_name);
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER events_changes AFTER INSERT OR UPDATE OR DELETE ON events
    FOR EACH ROW EXECUTE FUNCTION log_event_change();

-- Reminders already sent to chats, so each goes once.
CREATE TABLE calendar_reminders_sent (
    event_id UUID NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    occurrence_start TIMESTAMPTZ NOT NULL,
    minutes INT NOT NULL,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (event_id, occurrence_start, minutes)
);

-- App passwords: tokens that only work for CalDAV.
ALTER TABLE api_tokens ADD COLUMN scope TEXT NOT NULL DEFAULT 'api' CHECK (scope IN ('api', 'dav'));
