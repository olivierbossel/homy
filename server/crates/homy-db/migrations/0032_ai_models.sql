-- AI providers a household registers: Claude, OpenAI, Ollama or any OpenAI-compatible server.
CREATE TABLE ai_providers (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('claude', 'openai', 'ollama', 'compatible')),
    name TEXT NOT NULL,
    model TEXT NOT NULL,
    embed_model TEXT,
    base_url TEXT,
    -- Sealed with the server key.
    api_key BYTEA,
    -- A key stored before keys were sealed; the server seals it on start.
    legacy_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ai_providers_household ON ai_providers (household_id);
CREATE TRIGGER ai_providers_updated BEFORE UPDATE ON ai_providers FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- What each AI capability uses in a household. No row: chat and embeddings use the server
-- default, photo analysis is off.
CREATE TABLE ai_capabilities (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    capability TEXT NOT NULL CHECK (capability IN
        ('chat', 'embeddings', 'photo_search', 'photo_tags', 'photo_captions', 'photo_documents', 'faces')),
    source TEXT NOT NULL CHECK (source IN ('default', 'provider', 'local', 'off')),
    -- Deleting the provider puts the capability back to its default.
    provider_id UUID REFERENCES ai_providers(id) ON DELETE CASCADE,
    -- A model id from the catalog of models downloaded to this server.
    model_id TEXT,
    PRIMARY KEY (household_id, capability),
    CHECK ((source = 'provider') = (provider_id IS NOT NULL)),
    CHECK ((source = 'local') = (model_id IS NOT NULL)),
    CHECK (capability <> 'faces' OR source IN ('local', 'off'))
);
CREATE INDEX ai_capabilities_model ON ai_capabilities (model_id) WHERE model_id IS NOT NULL;

-- Downloads of local models on this installation (the files are in HOMY_DATA_DIR/models).
CREATE TABLE ai_models (
    id TEXT PRIMARY KEY,
    status TEXT NOT NULL CHECK (status IN ('downloading', 'ready', 'failed')),
    bytes_done BIGINT NOT NULL DEFAULT 0,
    bytes_total BIGINT NOT NULL DEFAULT 0,
    error TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Each household's former single provider becomes a registered provider used for chat (and, for
-- Ollama, for embeddings as before).
CREATE TEMP TABLE ai_moved AS
SELECT gen_random_uuid() AS id, household_id,
       COALESCE(provider, 'claude') AS kind, model, embed_model, ollama_url, api_key
FROM ai_settings
WHERE provider IN ('claude', 'ollama') OR (provider IS NULL AND api_key IS NOT NULL);

INSERT INTO ai_providers (id, household_id, kind, name, model, embed_model, base_url, legacy_key)
SELECT id, household_id, kind,
       CASE kind WHEN 'ollama' THEN 'Ollama' ELSE 'Claude' END,
       COALESCE(model, CASE kind WHEN 'ollama' THEN 'llama3.2-vision' ELSE 'claude-opus-5-5' END),
       CASE kind WHEN 'ollama' THEN embed_model END,
       CASE kind WHEN 'ollama' THEN ollama_url END,
       CASE kind WHEN 'claude' THEN api_key END
FROM ai_moved;

INSERT INTO ai_capabilities (household_id, capability, source, provider_id)
SELECT household_id, 'chat', 'provider', id FROM ai_moved;
INSERT INTO ai_capabilities (household_id, capability, source, provider_id)
SELECT household_id, 'embeddings', 'provider', id FROM ai_moved WHERE kind = 'ollama';
INSERT INTO ai_capabilities (household_id, capability, source)
SELECT household_id, c, 'off' FROM ai_settings, unnest(ARRAY['chat', 'embeddings']) AS c
WHERE provider = 'off';

DROP TABLE ai_moved;
DROP TABLE ai_settings;
