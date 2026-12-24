-- Files: what each member pinned (favorites) and opened or added lately (recents). A file or a
-- folder that is an item (an album, a Documents or Files folder, a photo…) is kept by its id, so
-- it stays pinned when it moves; other folders (a space, an app, a month) by their path.

CREATE TABLE files_favorites (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- `photo`, `document`, `inbox`, `file`, `album`, `docfolder`, `drive`; NULL: by path.
    item_kind TEXT,
    item_id UUID,
    path TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX files_favorites_one ON files_favorites
    (household_id, user_id, coalesce(item_id::text, path));

CREATE TABLE files_recent (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- `photo`, `document`, `inbox` or `file`.
    item_kind TEXT NOT NULL,
    item_id UUID NOT NULL,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (household_id, user_id, item_kind, item_id)
);
CREATE INDEX files_recent_at ON files_recent (household_id, user_id, at DESC);
