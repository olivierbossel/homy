-- What members say went wrong, in their words. Apart from the logs, which never hold any.
CREATE TABLE problem_reports (
    id           UUID PRIMARY KEY,
    at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    text         TEXT NOT NULL,
    -- The pattern of the screen it was made from (`/documents/$id`).
    screen       TEXT,
    version      TEXT NOT NULL,
    platform     TEXT,
    -- What the app did just before, oldest first.
    traces       UUID[] NOT NULL DEFAULT '{}',
    handled_at   TIMESTAMPTZ,
    alerted_at   TIMESTAMPTZ
);
CREATE INDEX problem_reports_household ON problem_reports (household_id, at DESC);
CREATE INDEX problem_reports_at ON problem_reports (at DESC);
CREATE INDEX problem_reports_user ON problem_reports (user_id, at DESC);
