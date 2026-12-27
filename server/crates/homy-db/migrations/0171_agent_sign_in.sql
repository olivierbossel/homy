-- AI agents (Claude, ChatGPT…) that sign in as a member with OAuth, for the MCP endpoint only.
CREATE TABLE oauth_clients (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    redirect_uris TEXT[] NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- What a member allowed an agent to do in a household.
CREATE TABLE oauth_grants (
    id           UUID PRIMARY KEY,
    client_id    TEXT NOT NULL REFERENCES oauth_clients(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    can_read     BOOLEAN NOT NULL,
    can_write    BOOLEAN NOT NULL,
    can_logs     BOOLEAN NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ,
    revoked_at   TIMESTAMPTZ,
    CHECK (can_read OR (can_logs AND NOT can_write))
);
CREATE INDEX oauth_grants_user ON oauth_grants (user_id, household_id);

CREATE TABLE oauth_codes (
    code_hash    BYTEA PRIMARY KEY,
    grant_id     UUID NOT NULL REFERENCES oauth_grants(id) ON DELETE CASCADE,
    redirect_uri TEXT NOT NULL,
    challenge    TEXT NOT NULL,
    expires_at   TIMESTAMPTZ NOT NULL,
    used_at      TIMESTAMPTZ
);

CREATE TABLE oauth_tokens (
    token_hash  BYTEA PRIMARY KEY,
    grant_id    UUID NOT NULL REFERENCES oauth_grants(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('access', 'refresh')),
    expires_at  TIMESTAMPTZ NOT NULL,
    -- A refresh token is used once; soon after, a repeat is a lost answer, later it is a theft.
    used_at     TIMESTAMPTZ
);
CREATE INDEX oauth_tokens_grant ON oauth_tokens (grant_id);

-- API tokens read logs only when the member asked for it.
ALTER TABLE api_tokens ADD COLUMN can_logs BOOLEAN NOT NULL DEFAULT false;
