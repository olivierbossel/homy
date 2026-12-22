-- Storages a household connects (S3, WebDAV, SFTP, SMB, a folder on the server), which data goes
-- where, and the readable paths files take there.

CREATE TABLE storage_locations (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('s3', 'webdav', 'sftp', 'smb', 'folder')),
    -- Host, bucket, share and so on; never secrets.
    config JSONB NOT NULL DEFAULT '{}',
    -- Credentials, sealed with the server key.
    secret BYTEA,
    -- The folder on the storage that Homy writes under.
    root TEXT NOT NULL DEFAULT 'Homy',
    status TEXT NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'unreachable')),
    last_error TEXT,
    checked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX storage_locations_household ON storage_locations(household_id);

-- Where each kind of data goes: `default`, `photos`, `documents`, `inbox` or `thumbnails`.
-- No row means the Homy server.
CREATE TABLE storage_routes (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    target TEXT NOT NULL,
    location_id UUID NOT NULL REFERENCES storage_locations(id),
    PRIMARY KEY (household_id, target)
);

-- NULL: on the Homy server, under the content-addressed `storage_key`. Otherwise `storage_key`
-- is the readable path below the location's root.
ALTER TABLE files ADD COLUMN location_id UUID REFERENCES storage_locations(id);
CREATE INDEX files_location ON files(location_id) WHERE location_id IS NOT NULL;

-- Paths taken (or being written) on each location, case-insensitively, so two files never share
-- one even while a move is in flight.
CREATE TABLE storage_paths (
    location_id UUID NOT NULL REFERENCES storage_locations(id) ON DELETE CASCADE,
    path_key TEXT NOT NULL,
    file_id UUID NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    PRIMARY KEY (location_id, path_key)
);
CREATE INDEX storage_paths_file ON storage_paths(file_id);

ALTER TABLE instance_settings
    ADD COLUMN external_storage TEXT NOT NULL DEFAULT 'owners'
        CHECK (external_storage IN ('off', 'admins', 'owners')),
    ADD COLUMN storage_private_networks BOOLEAN NOT NULL DEFAULT true;
