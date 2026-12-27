-- Jobs members can follow and managers can control: progress, pause, stop, and kinds turned off.
ALTER TABLE jobs DROP CONSTRAINT jobs_status_check;
ALTER TABLE jobs ADD CONSTRAINT jobs_status_check
    CHECK (status IN ('queued', 'running', 'done', 'failed', 'cancelled'));
ALTER TABLE jobs
    -- Who holds a running job: a worker that lost it changes nothing more.
    ADD COLUMN claim_id UUID,
    -- Held by a manager; it waits until resumed.
    ADD COLUMN paused_at TIMESTAMPTZ,
    -- What a manager asked of a running job; its worker obeys at its next heartbeat.
    ADD COLUMN stop_requested TEXT CHECK (stop_requested IN ('cancel', 'pause')),
    ADD COLUMN progress_done BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN progress_total BIGINT,
    ADD COLUMN started_at TIMESTAMPTZ,
    ADD COLUMN finished_at TIMESTAMPTZ,
    -- Time spent working on it, without the waits.
    ADD COLUMN active_ms BIGINT NOT NULL DEFAULT 0;

-- Kinds of jobs a household paused or turned off.
CREATE TABLE job_kind_settings (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    paused_at TIMESTAMPTZ,
    disabled_at TIMESTAMPTZ,
    updated_by UUID REFERENCES users(id) ON DELETE SET NULL,
    PRIMARY KEY (household_id, kind)
);

-- How fast a model is downloading.
ALTER TABLE ai_models ADD COLUMN bytes_per_second BIGINT;
