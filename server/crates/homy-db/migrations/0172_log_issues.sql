-- Errors of the same kind, followed from the first time to the fix.
CREATE TABLE log_issues (
    id            UUID PRIMARY KEY,
    -- What makes two errors the same: event, code, app, place and message without its variable parts.
    fingerprint   TEXT NOT NULL UNIQUE,
    event         TEXT NOT NULL,
    code          TEXT,
    app           TEXT,
    -- The route, the kind of job, or the line of code.
    place         TEXT,
    message       TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'fixed', 'ignored')),
    -- The version that has the fix.
    fixed_in      TEXT,
    count         BIGINT NOT NULL,
    first_seen    TIMESTAMPTZ NOT NULL,
    last_seen     TIMESTAMPTZ NOT NULL,
    first_version TEXT NOT NULL,
    last_version  TEXT NOT NULL,
    -- When it came back after a fix.
    returned_at   TIMESTAMPTZ,
    alerted_at    TIMESTAMPTZ,
    CHECK ((status = 'fixed') = (fixed_in IS NOT NULL))
);
CREATE INDEX log_issues_seen ON log_issues (last_seen DESC);

CREATE TABLE log_issue_households (
    issue_id     UUID NOT NULL REFERENCES log_issues(id) ON DELETE CASCADE,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    count        BIGINT NOT NULL,
    first_seen   TIMESTAMPTZ NOT NULL,
    last_seen    TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (issue_id, household_id)
);
CREATE INDEX log_issue_households_seen ON log_issue_households (household_id, last_seen DESC);

CREATE TABLE log_issue_notes (
    id        UUID PRIMARY KEY,
    issue_id  UUID NOT NULL REFERENCES log_issues(id) ON DELETE CASCADE,
    at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    user_id   UUID REFERENCES users(id) ON DELETE SET NULL,
    -- Written by the member's agent.
    by_agent  BOOLEAN NOT NULL,
    text      TEXT NOT NULL
);
CREATE INDEX log_issue_notes_issue ON log_issue_notes (issue_id, at);

ALTER TABLE log_events ADD COLUMN issue_id UUID;
CREATE INDEX log_events_issue ON log_events (issue_id, at DESC) WHERE issue_id IS NOT NULL;
