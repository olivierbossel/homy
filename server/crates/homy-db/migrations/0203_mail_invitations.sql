-- Invitations to events that came by email, for the member whose address received them. The last
-- version of each is kept once answered, so that a later one is compared with it.
CREATE TABLE mail_invitations (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    uid TEXT NOT NULL,
    sequence INT NOT NULL DEFAULT 0,
    -- The calendar part as received.
    ics TEXT NOT NULL,
    title TEXT NOT NULL,
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL,
    all_day BOOLEAN NOT NULL,
    tz TEXT NOT NULL,
    location TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    rrule TEXT,
    meeting_url TEXT,
    organizer_email TEXT,
    organizer_name TEXT NOT NULL DEFAULT '',
    -- The member's address among the guests; none when it was forwarded or sent to a list.
    invited_as TEXT,
    -- `cancelled`: the organizer called it off after the member added it; they say what to do with it.
    -- `gone`: nothing to answer any more.
    status TEXT NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'accepted', 'tentative', 'declined', 'cancelled', 'gone')),
    -- The event it made in a calendar.
    event_id UUID REFERENCES events(id) ON DELETE SET NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (household_id, user_id, uid)
);
CREATE INDEX mail_invitations_waiting ON mail_invitations (household_id, user_id)
    WHERE status IN ('waiting', 'cancelled');
CREATE INDEX mail_invitations_event ON mail_invitations (event_id) WHERE event_id IS NOT NULL;
ALTER TABLE mailbox_messages ADD COLUMN invitations UUID[] NOT NULL DEFAULT '{}';
