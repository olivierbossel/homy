-- Incoming files waiting to be read, reviewed and filed.
CREATE TABLE inbox_items (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    file_id UUID NOT NULL REFERENCES files(id) ON DELETE RESTRICT,
    source TEXT NOT NULL DEFAULT 'app' CHECK (source IN ('app', 'agent', 'email')),
    note TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'processing'
        CHECK (status IN ('processing', 'review', 'filed', 'dismissed', 'failed')),
    extraction JSONB,
    confidence REAL,
    suggested_kind TEXT,
    error TEXT,
    filed_as TEXT,
    filed_id UUID,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX inbox_household_status ON inbox_items (household_id, status, created_at DESC);
CREATE TRIGGER inbox_items_updated BEFORE UPDATE ON inbox_items FOR EACH ROW EXECUTE FUNCTION set_updated_at();
