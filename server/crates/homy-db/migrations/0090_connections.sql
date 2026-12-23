-- Connected accounts: one sign-in per provider account, feeding mail, calendars (and later
-- contacts). Email addresses and calendar accounts link to the connection that holds the
-- credentials; existing ones are adopted by the server at startup (their secrets are sealed with
-- the server key, so SQL can't move them).

-- The installation's OAuth clients, for every service (was email only).
ALTER TABLE mail_oauth_clients RENAME TO oauth_providers;

-- Which catalog providers members may use, and for which services. No row: on, every service.
CREATE TABLE connection_providers (
    provider   TEXT PRIMARY KEY,
    enabled    BOOLEAN NOT NULL DEFAULT true,
    services   TEXT[] NOT NULL DEFAULT '{mail,calendar,contacts}',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE connections (
    id                UUID PRIMARY KEY,
    household_id      UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id           UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- A catalog id: google, microsoft, icloud, fastmail, nextcloud, other…
    provider          TEXT NOT NULL,
    -- The login: an email address, or a user name.
    account           TEXT NOT NULL CHECK (length(trim(account)) > 0),
    -- {"imap": {"host", "port", "tls"}, "smtp": {…}, "caldav": "https://…", "carddav": "…"}
    servers           JSONB NOT NULL DEFAULT '{}',
    -- Sealed JSON (server key): a password, or OAuth grants and their access tokens.
    credentials       BYTEA NOT NULL,
    services          TEXT[] NOT NULL DEFAULT '{}',
    mail_agent_access TEXT NOT NULL DEFAULT 'none'
        CHECK (mail_agent_access IN ('none', 'read', 'draft', 'send')),
    status            TEXT NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'error', 'reauth')),
    last_error        TEXT,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX connections_member_account
    ON connections (household_id, user_id, provider, lower(account));
CREATE TRIGGER connections_updated BEFORE UPDATE ON connections
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- A sign-in in progress (OAuth, or Nextcloud's login flow): works once, for 15 minutes.
CREATE TABLE connection_oauth_states (
    state_hash    BYTEA PRIMARY KEY,
    household_id  UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider      TEXT NOT NULL,
    -- Who started it: `connections`, `mail` or `calendar` (where the member goes back to).
    origin        TEXT NOT NULL DEFAULT 'connections',
    services      TEXT[] NOT NULL,
    -- PKCE verifier, or Nextcloud's poll token.
    verifier      TEXT NOT NULL,
    -- The redirect URI, or Nextcloud's poll endpoint.
    redirect_uri  TEXT NOT NULL,
    return_to     TEXT,
    connection_id UUID REFERENCES connections(id) ON DELETE CASCADE,
    -- Choices made before the sign-in: assistant access, mail look back and monitors, Teams…
    options       JSONB NOT NULL DEFAULT '{}',
    expires_at    TIMESTAMPTZ NOT NULL
);

-- Services hang off a connection; their secrets live there.
ALTER TABLE mailboxes
    ADD COLUMN connection_id UUID REFERENCES connections(id) ON DELETE CASCADE,
    ALTER COLUMN secret DROP NOT NULL;
CREATE UNIQUE INDEX mailboxes_connection ON mailboxes (connection_id)
    WHERE connection_id IS NOT NULL;

ALTER TABLE calendar_accounts
    ADD COLUMN connection_id UUID REFERENCES connections(id) ON DELETE CASCADE,
    ALTER COLUMN credentials DROP NOT NULL;
CREATE UNIQUE INDEX calendar_accounts_connection ON calendar_accounts (connection_id)
    WHERE connection_id IS NOT NULL;

-- Sign-ins of the old flows that were still open are dropped: the member starts again.
DROP TABLE mailbox_oauth_pending;
