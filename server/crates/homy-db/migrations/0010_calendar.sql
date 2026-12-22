CREATE TABLE events (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    uid TEXT NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL CHECK (ends_at >= starts_at),
    all_day BOOLEAN NOT NULL DEFAULT false,
    tz TEXT NOT NULL DEFAULT 'UTC',
    location TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    rrule TEXT,
    exdates TIMESTAMPTZ[] NOT NULL DEFAULT '{}',
    source TEXT NOT NULL DEFAULT 'homy' CHECK (source IN ('homy', 'ics')),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX events_household_uid ON events (household_id, uid);
CREATE INDEX events_household_start ON events (household_id, starts_at);
CREATE TRIGGER events_updated BEFORE UPDATE ON events FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE calendar_feeds (
    household_id UUID PRIMARY KEY REFERENCES households(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
