-- Encryption at rest with age: whole storages, and members' private spaces. Each key is an age
-- X25519 identity, sealed with the server key.
CREATE TABLE storage_identities (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('location', 'private')),
    identity BYTEA NOT NULL,
    recipient TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE storage_locations
    ADD COLUMN encrypted BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN identity_id UUID REFERENCES storage_identities(id);

ALTER TABLE households
    ADD COLUMN encrypt_private BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN private_identity_id UUID REFERENCES storage_identities(id);

-- The key a stored file is encrypted with; NULL: stored as is.
ALTER TABLE files ADD COLUMN identity_id UUID REFERENCES storage_identities(id);
