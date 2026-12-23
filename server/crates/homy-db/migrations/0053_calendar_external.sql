-- External calendars: accounts a member connects (CalDAV, Google, Microsoft, an ICS link) and
-- the calendars added from them. Their events live in `events` like local ones.
CREATE TABLE calendar_accounts (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- Whose credentials these are.
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider     TEXT NOT NULL CHECK (provider IN ('caldav', 'google', 'microsoft', 'ics')),
    -- What the member recognises it by: an email or a host.
    display      TEXT NOT NULL,
    -- Sealed JSON (server key): URL and password, or OAuth tokens.
    credentials  BYTEA NOT NULL,
    status       TEXT NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'error', 'reauth')),
    last_error   TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX calendar_accounts_user ON calendar_accounts (household_id, user_id);

ALTER TABLE calendars
    ADD COLUMN account_id UUID REFERENCES calendar_accounts(id) ON DELETE CASCADE,
    -- The calendar on the provider: a collection URL, or a provider id.
    ADD COLUMN remote_id TEXT,
    -- The provider doesn't let this account write (and ICS links never do).
    ADD COLUMN read_only BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN synced_at TIMESTAMPTZ,
    ADD COLUMN sync_error TEXT;
CREATE UNIQUE INDEX calendars_remote ON calendars (account_id, remote_id) WHERE account_id IS NOT NULL;

-- Where each event is on the provider (href or id) and its version there; `remote_dirty` marks a
-- Homy-side change still to send.
ALTER TABLE events
    ADD COLUMN remote_href TEXT,
    ADD COLUMN remote_etag TEXT,
    ADD COLUMN remote_dirty BOOLEAN NOT NULL DEFAULT false;
CREATE INDEX events_remote_dirty ON events (calendar_id) WHERE remote_dirty;

-- Events removed in Homy that the provider still has.
CREATE TABLE calendar_remote_deletes (
    calendar_id UUID NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    remote_href TEXT NOT NULL,
    remote_etag TEXT,
    PRIMARY KEY (calendar_id, remote_href)
);

-- Pending OAuth sign-ins (Google, Microsoft): the browser comes back with `state`.
CREATE TABLE calendar_oauth_states (
    state_hash   BYTEA PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider     TEXT NOT NULL,
    verifier     TEXT NOT NULL,
    redirect_uri TEXT NOT NULL,
    return_to    TEXT NOT NULL,
    account_id   UUID REFERENCES calendar_accounts(id) ON DELETE CASCADE,
    expires_at   TIMESTAMPTZ NOT NULL
);

-- Changes made in Homy (the app, agents, devices over CalDAV) to an external calendar are sent
-- to the provider. The sync itself sets `homy.syncing` so what it writes isn't sent back.
CREATE FUNCTION mark_remote_dirty() RETURNS trigger AS $$
DECLARE
    syncing BOOLEAN := coalesce(current_setting('homy.syncing', true), '') = 'on';
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF NOT syncing THEN
            IF OLD.parent_id IS NULL AND OLD.remote_href IS NOT NULL THEN
                INSERT INTO calendar_remote_deletes (calendar_id, remote_href, remote_etag)
                SELECT OLD.calendar_id, OLD.remote_href, OLD.remote_etag
                WHERE EXISTS (SELECT 1 FROM calendars WHERE id = OLD.calendar_id)
                ON CONFLICT DO NOTHING;
            ELSIF OLD.parent_id IS NOT NULL THEN
                UPDATE events SET remote_dirty = true WHERE id = OLD.parent_id;
            END IF;
        END IF;
        RETURN OLD;
    END IF;
    IF syncing THEN
        RETURN NEW;
    END IF;
    -- Moved out of an external calendar: it goes away there.
    IF TG_OP = 'UPDATE' AND NEW.calendar_id <> OLD.calendar_id AND OLD.remote_href IS NOT NULL
       AND OLD.parent_id IS NULL THEN
        INSERT INTO calendar_remote_deletes (calendar_id, remote_href, remote_etag)
        VALUES (OLD.calendar_id, OLD.remote_href, OLD.remote_etag) ON CONFLICT DO NOTHING;
        NEW.remote_href := NULL;
        NEW.remote_etag := NULL;
    END IF;
    IF EXISTS (SELECT 1 FROM calendars WHERE id = NEW.calendar_id AND account_id IS NOT NULL) THEN
        IF NEW.parent_id IS NULL THEN
            NEW.remote_dirty := true;
        ELSE
            UPDATE events SET remote_dirty = true WHERE id = NEW.parent_id;
        END IF;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER events_remote_dirty_change BEFORE INSERT OR UPDATE ON events
    FOR EACH ROW EXECUTE FUNCTION mark_remote_dirty();
CREATE TRIGGER events_remote_dirty_delete AFTER DELETE ON events
    FOR EACH ROW EXECUTE FUNCTION mark_remote_dirty();
