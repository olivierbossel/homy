-- One-use links to an Apple configuration profile that adds the member's calendars to a device.
-- The app password is made when the link is opened, so no secret is stored here.
CREATE TABLE calendar_profile_links (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash   BYTEA NOT NULL UNIQUE,
    name         TEXT NOT NULL,
    server_url   TEXT NOT NULL,
    expires_at   TIMESTAMPTZ NOT NULL,
    used_at      TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX calendar_profile_links_user ON calendar_profile_links (household_id, user_id);
