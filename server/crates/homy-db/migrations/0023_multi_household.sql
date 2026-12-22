-- Several households per installation: open the one used last, and one Telegram bot per household.
ALTER TABLE household_members ADD COLUMN last_used_at TIMESTAMPTZ;
CREATE UNIQUE INDEX channel_settings_telegram_token
    ON channel_settings (telegram_token) WHERE telegram_token IS NOT NULL;
