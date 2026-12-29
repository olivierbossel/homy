-- Calendar: links that let anyone holding them see one or several calendars, without an account,
-- as `contact_shares` do for address books.

CREATE TABLE calendar_shares (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- The calendars' names when the link was made, for the list once they are gone.
    name TEXT NOT NULL,
    -- The name its creator gave the link, in place of the calendars' names.
    title TEXT,
    token_hash BYTEA NOT NULL UNIQUE,
    token_sealed BYTEA NOT NULL,
    expires_at TIMESTAMPTZ,
    password_hash TEXT,
    -- Visitors may save the events as an .ics file.
    allow_download BOOLEAN NOT NULL DEFAULT true,
    -- Notes and meeting links are often private: only when the creator says so.
    include_notes BOOLEAN NOT NULL DEFAULT false,
    -- Visitors may add, change and delete events: only when the creator says so.
    allow_edit BOOLEAN NOT NULL DEFAULT false,
    -- `active`, `pending` (a child's link, waiting for a guardian) or `refused`.
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'pending', 'refused')),
    revoked_at TIMESTAMPTZ,
    views INTEGER NOT NULL DEFAULT 0,
    last_viewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX calendar_shares_creator ON calendar_shares (household_id, created_by);

CREATE TABLE calendar_share_calendars (
    share_id UUID NOT NULL REFERENCES calendar_shares(id) ON DELETE CASCADE,
    calendar_id UUID NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    PRIMARY KEY (share_id, calendar_id)
);
CREATE INDEX calendar_share_calendars_calendar ON calendar_share_calendars (calendar_id);
