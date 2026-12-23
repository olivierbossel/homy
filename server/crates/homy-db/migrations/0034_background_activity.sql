-- Background activity: the owner can pause a household's jobs and dismiss failures.
ALTER TABLE households ADD COLUMN jobs_paused_at TIMESTAMPTZ;
ALTER TABLE jobs ADD COLUMN dismissed_at TIMESTAMPTZ;
CREATE INDEX jobs_activity ON jobs (household_id, status, updated_at DESC);
