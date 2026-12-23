-- Guests, organizer and meeting links on events; Zoom accounts for meeting links.

ALTER TABLE events
    ADD COLUMN organizer_email TEXT,
    ADD COLUMN organizer_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN meeting_url TEXT,
    -- Bumped when guests need to hear about a change (iMIP SEQUENCE).
    ADD COLUMN sequence INT NOT NULL DEFAULT 0;

CREATE TABLE event_attendees (
    id            UUID PRIMARY KEY,
    event_id      UUID NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    household_id  UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    email         TEXT NOT NULL CHECK (position('@' in email) > 1),
    name          TEXT NOT NULL DEFAULT '',
    -- The household member with this email, if any.
    user_id       UUID REFERENCES users(id) ON DELETE SET NULL,
    partstat      TEXT NOT NULL DEFAULT 'needs-action'
                  CHECK (partstat IN ('needs-action', 'accepted', 'tentative', 'declined')),
    -- The event sequence this guest was last emailed for.
    notified_seq  INT,
    responded_at  TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX event_attendees_email ON event_attendees (event_id, lower(email));
CREATE INDEX event_attendees_user ON event_attendees (user_id) WHERE user_id IS NOT NULL;

ALTER TABLE calendar_accounts DROP CONSTRAINT calendar_accounts_provider_check;
ALTER TABLE calendar_accounts ADD CONSTRAINT calendar_accounts_provider_check
    CHECK (provider IN ('caldav', 'google', 'microsoft', 'ics', 'zoom'));
