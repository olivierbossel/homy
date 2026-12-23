-- Settings of an app: for the whole household (user_id NULL) or for one member.
CREATE TABLE app_settings (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    app TEXT NOT NULL,
    user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    settings JSONB NOT NULL DEFAULT '{}',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX app_settings_scope
    ON app_settings (household_id, app, coalesce(user_id, '00000000-0000-0000-0000-000000000000'));
