-- Files: links that let anyone holding them see a file or a folder, without an account. The link
-- token is kept as a hash (to find it) and sealed with the server key (so its creator can copy it
-- again). A link shows its item only while the creator still sees it and it isn't in the Trash.

CREATE TABLE file_shares (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- `photo`, `document`, `inbox`, `file`, `album`, `docfolder` or `drive`.
    item_kind TEXT NOT NULL,
    item_id UUID NOT NULL,
    -- The item's name when the link was made, for the list once the item is gone.
    name TEXT NOT NULL,
    token_hash BYTEA NOT NULL UNIQUE,
    token_sealed BYTEA NOT NULL,
    expires_at TIMESTAMPTZ,
    password_hash TEXT,
    allow_download BOOLEAN NOT NULL DEFAULT true,
    -- `active`, `pending` (a child's link, waiting for a guardian) or `refused`.
    status TEXT NOT NULL DEFAULT 'active',
    revoked_at TIMESTAMPTZ,
    views INTEGER NOT NULL DEFAULT 0,
    last_viewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX file_shares_item ON file_shares (household_id, item_kind, item_id);
CREATE INDEX file_shares_creator ON file_shares (household_id, created_by);
