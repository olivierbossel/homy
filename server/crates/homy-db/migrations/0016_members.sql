-- Per-member policy: what the owner lets each member use.
ALTER TABLE household_members
    ADD COLUMN profile             TEXT    NOT NULL DEFAULT 'adult' CHECK (profile IN ('adult', 'child')),
    -- Apps turned off for this member, on top of the household's apps.
    ADD COLUMN disabled_apps       TEXT[]  NOT NULL DEFAULT '{}',
    -- NULL: the household default quota.
    ADD COLUMN storage_quota_bytes BIGINT  CHECK (storage_quota_bytes IS NULL OR storage_quota_bytes >= 0),
    ADD COLUMN ai_enabled          BOOLEAN NOT NULL DEFAULT true,
    -- NULL: no limit.
    ADD COLUMN ai_monthly_messages INT     CHECK (ai_monthly_messages IS NULL OR ai_monthly_messages >= 0),
    ADD COLUMN ai_monthly_scans    INT     CHECK (ai_monthly_scans IS NULL OR ai_monthly_scans >= 0),
    ADD COLUMN channels_allowed    BOOLEAN NOT NULL DEFAULT true,
    ADD COLUMN assistant_can_write BOOLEAN NOT NULL DEFAULT true;

-- Storage quotas: the default for members and the shared Family space. NULL: no limit.
ALTER TABLE households
    ADD COLUMN default_quota_bytes BIGINT CHECK (default_quota_bytes IS NULL OR default_quota_bytes >= 0),
    ADD COLUMN shared_quota_bytes  BIGINT CHECK (shared_quota_bytes IS NULL OR shared_quota_bytes >= 0);

-- Language, theme, time zone, default space: they follow the member across devices.
ALTER TABLE users ADD COLUMN preferences JSONB NOT NULL DEFAULT '{}';

-- AI use per member and month. Household-level work uses the nil UUID as user_id.
CREATE TABLE ai_usage (
    household_id  UUID   NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id       UUID   NOT NULL,
    month         DATE   NOT NULL,
    kind          TEXT   NOT NULL CHECK (kind IN ('chat', 'scan', 'categorize')),
    calls         INT    NOT NULL DEFAULT 0,
    input_tokens  BIGINT NOT NULL DEFAULT 0,
    output_tokens BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (household_id, user_id, month, kind)
);
