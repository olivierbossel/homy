-- Folders already on a connected storage, indexed in place: their files become photos or
-- documents without being copied. Imported files keep their own path and are never moved,
-- renamed or encrypted by Homy.
CREATE TABLE storage_imports (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    location_id UUID NOT NULL REFERENCES storage_locations(id),
    -- Relative to the storage itself (not to the location's Homy folder).
    path TEXT NOT NULL,
    target TEXT NOT NULL CHECK (target IN ('photos', 'documents')),
    -- The space the items go to; NULL is Family.
    owner_id UUID REFERENCES users(id) ON DELETE SET NULL,
    -- Deleting an item in Homy also deletes its file on the storage.
    delete_files BOOLEAN NOT NULL DEFAULT false,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'scanning', 'ok', 'unreachable')),
    last_error TEXT,
    scanned_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (location_id, path)
);
CREATE INDEX storage_imports_household ON storage_imports (household_id);

-- `storage_key` of an imported file is its path from the storage's top, with a leading `/`.
ALTER TABLE files ADD COLUMN import_id UUID REFERENCES storage_imports(id);
-- Unix seconds, as the storage reported them: with the size, how a rescan sees a change.
ALTER TABLE files ADD COLUMN source_modified BIGINT;
CREATE UNIQUE INDEX files_import_path ON files (import_id, storage_key) WHERE import_id IS NOT NULL;

-- Files deleted in Homy that a rescan must not bring back.
CREATE TABLE storage_import_skips (
    import_id UUID NOT NULL REFERENCES storage_imports(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    PRIMARY KEY (import_id, path)
);
