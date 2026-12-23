-- Exports and imports of a member's data (.homy archives).
CREATE TABLE data_exports (
    id uuid PRIMARY KEY,
    household_id uuid NOT NULL REFERENCES households ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    -- mine | everything | space (a former member's space, by the owner)
    scope text NOT NULL CHECK (scope IN ('mine', 'everything', 'space')),
    space_id uuid REFERENCES spaces ON DELETE SET NULL,
    status text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'ready', 'failed')),
    size_bytes bigint,
    counts jsonb NOT NULL DEFAULT '{}',
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz,
    expires_at timestamptz NOT NULL DEFAULT now() + interval '7 days',
    -- The secret of the download link (a plain link, so a browser saves the archive as it
    -- comes, without holding it in memory).
    download_key text NOT NULL
);
CREATE INDEX data_exports_user ON data_exports (household_id, user_id, created_at DESC);

CREATE TABLE data_imports (
    id uuid PRIMARY KEY,
    household_id uuid NOT NULL REFERENCES households ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    -- mine | family
    target text NOT NULL CHECK (target IN ('mine', 'family')),
    filename text NOT NULL,
    status text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
    summary jsonb NOT NULL DEFAULT '{}',
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz
);
CREATE INDEX data_imports_user ON data_imports (household_id, user_id, created_at DESC);
