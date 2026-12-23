-- Members' email addresses that Homy reads (IMAP), and what was picked up from them.
CREATE TABLE mailboxes (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (provider IN ('imap', 'google', 'microsoft')),
    address TEXT NOT NULL CHECK (length(trim(address)) > 2),
    host TEXT NOT NULL,
    port INT NOT NULL CHECK (port BETWEEN 1 AND 65535),
    tls BOOLEAN NOT NULL DEFAULT true,
    username TEXT NOT NULL,
    -- The password, or the OAuth refresh token, sealed with the server key.
    secret BYTEA NOT NULL,
    folder TEXT NOT NULL DEFAULT 'INBOX',
    -- [{ "kind": "bills", "from": "assura, swisscom", "subject": "" }]
    monitors JSONB NOT NULL DEFAULT '[]',
    lookback_days INT NOT NULL DEFAULT 0 CHECK (lookback_days BETWEEN 0 AND 365),
    uid_validity BIGINT,
    last_uid BIGINT,
    paused BOOLEAN NOT NULL DEFAULT false,
    last_error TEXT,
    last_checked_at TIMESTAMPTZ,
    next_check_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX mailboxes_member_address ON mailboxes (household_id, user_id, lower(address));
CREATE INDEX mailboxes_due ON mailboxes (next_check_at) WHERE NOT paused;
CREATE TRIGGER mailboxes_updated BEFORE UPDATE ON mailboxes FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Messages that matched a monitor (other mail is never stored).
CREATE TABLE mailbox_messages (
    id UUID PRIMARY KEY,
    mailbox_id UUID NOT NULL REFERENCES mailboxes(id) ON DELETE CASCADE,
    uid BIGINT NOT NULL,
    message_id TEXT NOT NULL,
    sent_at TIMESTAMPTZ,
    sender TEXT NOT NULL DEFAULT '',
    subject TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('handled', 'ignored', 'failed')),
    -- Inbox items made from the attachments.
    items UUID[] NOT NULL DEFAULT '{}',
    error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX mailbox_messages_once ON mailbox_messages (mailbox_id, message_id);
CREATE INDEX mailbox_messages_recent ON mailbox_messages (mailbox_id, created_at DESC);

-- A Google or Microsoft sign-in in progress.
CREATE TABLE mailbox_oauth_pending (
    state TEXT PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    verifier TEXT NOT NULL,
    redirect_uri TEXT NOT NULL,
    lookback_days INT NOT NULL DEFAULT 0,
    monitors JSONB NOT NULL DEFAULT '[]',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The installation's OAuth clients for email sign-in.
CREATE TABLE mail_oauth_clients (
    provider TEXT PRIMARY KEY CHECK (provider IN ('google', 'microsoft')),
    client_id TEXT NOT NULL CHECK (length(trim(client_id)) > 0),
    client_secret BYTEA NOT NULL,
    tenant TEXT NOT NULL DEFAULT 'common',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
