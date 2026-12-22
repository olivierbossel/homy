CREATE TABLE contacts (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    uid TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person', 'organization')),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    organization TEXT NOT NULL DEFAULT '',
    emails TEXT[] NOT NULL DEFAULT '{}',
    phones TEXT[] NOT NULL DEFAULT '{}',
    address TEXT NOT NULL DEFAULT '',
    birthday DATE,
    notes TEXT NOT NULL DEFAULT '',
    tags TEXT[] NOT NULL DEFAULT '{}',
    favorite BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX contacts_household_uid ON contacts (household_id, uid);
CREATE INDEX contacts_household_name ON contacts (household_id, lower(name));
CREATE INDEX contacts_name_trgm ON contacts USING gin (name gin_trgm_ops);
CREATE TRIGGER contacts_updated BEFORE UPDATE ON contacts FOR EACH ROW EXECUTE FUNCTION set_updated_at();
