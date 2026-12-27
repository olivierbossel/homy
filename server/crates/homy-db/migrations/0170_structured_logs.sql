-- What happens on the installation, kept for the time its admins choose. One partition per day,
-- made by homy-logs: forgetting a day gives its disk space back at once. No foreign keys: a log
-- entry never stands in the way of what it is about.
CREATE TABLE log_events (
    id           UUID NOT NULL,
    at           TIMESTAMPTZ NOT NULL,
    -- 1 debug, 2 info, 3 warning, 4 error.
    level        SMALLINT NOT NULL,
    -- 'server', 'job', 'app' or 'agent'.
    source       TEXT NOT NULL,
    event        TEXT NOT NULL,
    message      TEXT NOT NULL,
    code         TEXT,
    -- What one action caused shares one trace: its request, the jobs it queued, their calls.
    trace_id     UUID,
    household_id UUID,
    space_id     UUID,
    user_id      UUID,
    token_id     UUID,
    app          TEXT,
    route        TEXT,
    status       SMALLINT,
    duration_ms  BIGINT,
    job_id       UUID,
    item_id      UUID,
    version      TEXT NOT NULL,
    details      JSONB NOT NULL DEFAULT '{}',
    PRIMARY KEY (at, id)
) PARTITION BY RANGE (at);
CREATE INDEX log_events_household ON log_events (household_id, at DESC);
CREATE INDEX log_events_trace ON log_events (trace_id);
CREATE INDEX log_events_problems ON log_events (at DESC) WHERE level >= 3;

ALTER TABLE instance_settings
    ADD COLUMN log_retention_days INT NOT NULL DEFAULT 30
        CHECK (log_retention_days BETWEEN 1 AND 365),
    ADD COLUMN log_max_mb INT NOT NULL DEFAULT 1024 CHECK (log_max_mb BETWEEN 50 AND 102400),
    -- Until then everything is recorded, for one household or (NULL) for all.
    ADD COLUMN log_detail_until TIMESTAMPTZ,
    ADD COLUMN log_detail_household UUID REFERENCES households(id) ON DELETE SET NULL;

-- Whose action queued a job, and the trace it goes on.
ALTER TABLE jobs ADD COLUMN trace_id UUID, ADD COLUMN user_id UUID;
