-- Document scanning: a member photographs pages, adjusts each one, then saves them as one PDF
-- document. Until then the photos wait in HOMY_DATA_DIR/scans/<scan>/ and the session expires
-- after a day without activity.
CREATE TABLE scans (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX scans_expiry ON scans (expires_at);

CREATE TABLE scan_pages (
    id UUID PRIMARY KEY,
    scan_id UUID NOT NULL REFERENCES scans(id) ON DELETE CASCADE,
    ord INT NOT NULL,
    -- The stored photo, upright.
    width INT NOT NULL,
    height INT NOT NULL,
    -- The page's four corners as fractions of the photo, clockwise from the top left.
    corners JSONB NOT NULL,
    -- Whether the corners were found in the photo (false: the whole photo).
    detected BOOLEAN NOT NULL,
    rotation INT NOT NULL DEFAULT 0 CHECK (rotation IN (0, 90, 180, 270)),
    mode TEXT NOT NULL DEFAULT 'auto' CHECK (mode IN ('auto', 'color', 'gray', 'bw', 'original')),
    -- Bumped on every change, so clients can tell a preview is stale.
    version INT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX scan_pages_scan ON scan_pages (scan_id, ord);
