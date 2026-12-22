-- Telegram and WhatsApp access to the assistant and the inbox.

CREATE TABLE channel_settings (
    household_id          UUID PRIMARY KEY REFERENCES households(id) ON DELETE CASCADE,
    telegram_token        TEXT,
    telegram_username     TEXT,
    telegram_offset       BIGINT NOT NULL DEFAULT 0,
    whatsapp_phone_id     TEXT,
    whatsapp_token        TEXT,
    whatsapp_app_secret   TEXT,
    whatsapp_verify_token TEXT,
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER channel_settings_updated BEFORE UPDATE ON channel_settings
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE channel_links (
    id              UUID PRIMARY KEY,
    household_id    UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel         TEXT NOT NULL CHECK (channel IN ('telegram', 'whatsapp')),
    external_id     TEXT NOT NULL,
    display_name    TEXT NOT NULL DEFAULT '',
    lang            TEXT NOT NULL DEFAULT 'en',
    tz              TEXT NOT NULL DEFAULT 'UTC',
    conversation_id UUID REFERENCES assistant_conversations(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at    TIMESTAMPTZ,
    UNIQUE (household_id, channel, external_id)
);
CREATE INDEX channel_links_user ON channel_links (household_id, user_id);

CREATE TABLE channel_link_codes (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    code_hash    BYTEA NOT NULL,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel      TEXT NOT NULL CHECK (channel IN ('telegram', 'whatsapp')),
    lang         TEXT NOT NULL DEFAULT 'en',
    tz           TEXT NOT NULL DEFAULT 'UTC',
    expires_at   TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (household_id, code_hash)
);
