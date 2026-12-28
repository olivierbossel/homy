-- The signatures members drew and kept, to sign PDFs with. Private to each one, and sealed with the
-- server's key. They go with the member.
CREATE TABLE signatures (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL,
    user_id UUID NOT NULL,
    -- The strokes or the typed name, as JSON (see homy-core/src/signatures.rs).
    sealed BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (household_id, user_id)
        REFERENCES household_members(household_id, user_id) ON DELETE CASCADE
);
CREATE INDEX signatures_of ON signatures (household_id, user_id, created_at);
