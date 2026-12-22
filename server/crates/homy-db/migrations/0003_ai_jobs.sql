-- AI provider settings, one row per household (NULL = use the server default).
CREATE TABLE ai_settings (
    household_id UUID PRIMARY KEY REFERENCES households(id) ON DELETE CASCADE,
    provider TEXT CHECK (provider IN ('claude', 'ollama', 'off')),
    model TEXT,
    api_key TEXT,
    ollama_url TEXT,
    embed_model TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER ai_settings_updated BEFORE UPDATE ON ai_settings FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Durable background jobs.
CREATE TABLE jobs (
    id UUID PRIMARY KEY,
    household_id UUID REFERENCES households(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}',
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
    attempts INT NOT NULL DEFAULT 0,
    max_attempts INT NOT NULL DEFAULT 5,
    run_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    locked_at TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER jobs_updated BEFORE UPDATE ON jobs FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE INDEX jobs_due ON jobs (run_at) WHERE status IN ('queued', 'running');
CREATE INDEX jobs_household ON jobs (household_id, kind, created_at DESC);
