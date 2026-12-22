-- Phone photo backup: a member's devices, the rule of each phone folder, which phone assets are
-- on Homy, and resumable uploads.
CREATE TABLE devices (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    platform TEXT NOT NULL CHECK (platform IN ('ios', 'android', 'other')),
    app_version TEXT NOT NULL DEFAULT '',
    -- Wi-Fi only, charging only, edited versions, smart sorting.
    settings JSONB NOT NULL DEFAULT '{}',
    -- What the phone last reported: assets waiting and failed.
    pending INT NOT NULL DEFAULT 0,
    failed INT NOT NULL DEFAULT 0,
    last_seen TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_sync TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX devices_member ON devices (household_id, user_id);

-- A folder (album or bucket) on the phone and where its photos go.
CREATE TABLE device_folders (
    device_id UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    folder_id TEXT NOT NULL,
    name TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT false,
    album_id UUID REFERENCES albums(id) ON DELETE SET NULL,
    space TEXT NOT NULL DEFAULT 'mine' CHECK (space IN ('mine', 'family')),
    pattern TEXT,
    item_count INT,
    position INT NOT NULL DEFAULT 0,
    PRIMARY KEY (device_id, folder_id)
);

-- A phone asset (one version of it) backed up to Homy. `file_id` turns NULL once the copy on
-- Homy is deleted: the phone must then neither upload it again nor free it.
CREATE TABLE device_assets (
    device_id UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    local_id TEXT NOT NULL,
    version TEXT NOT NULL DEFAULT 'original' CHECK (version IN ('original', 'edited', 'motion')),
    sha256 TEXT NOT NULL,
    size_bytes BIGINT NOT NULL DEFAULT 0,
    file_id UUID REFERENCES files(id) ON DELETE SET NULL,
    photo_id UUID REFERENCES photos(id) ON DELETE SET NULL,
    inbox_item_id UUID REFERENCES inbox_items(id) ON DELETE SET NULL,
    taken_at TIMESTAMPTZ,
    backed_up_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (device_id, local_id, version)
);
CREATE INDEX device_assets_file ON device_assets (file_id);

-- A file sent in chunks; the bytes wait in HOMY_DATA_DIR/uploads until it is complete.
CREATE TABLE uploads (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    mime TEXT,
    size_bytes BIGINT NOT NULL,
    sha256 TEXT NOT NULL,
    received BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX uploads_expiry ON uploads (expires_at);
