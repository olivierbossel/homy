-- Links to albums: visitors may add photos, and the location may be left out of what they get.
ALTER TABLE file_shares ADD COLUMN allow_uploads BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE file_shares ADD COLUMN strip_location BOOLEAN NOT NULL DEFAULT false;

-- What visitors sent, until someone who can edit the album accepts it (it becomes a photo) or
-- declines it (it is deleted). Not a photo yet: nothing else in Homy shows it.
CREATE TABLE share_uploads (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    share_id UUID REFERENCES file_shares(id) ON DELETE SET NULL,
    -- Unset once the album is deleted; the row and its files then go with the hourly sweep.
    album_id UUID REFERENCES albums(id) ON DELETE SET NULL,
    file_id UUID NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    thumb_file_id UUID REFERENCES files(id) ON DELETE SET NULL,
    -- `photo` or `video`.
    kind TEXT NOT NULL,
    -- What the visitor calls themselves, if they said.
    visitor_name TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX share_uploads_album ON share_uploads (household_id, album_id);
CREATE INDEX share_uploads_share ON share_uploads (share_id);
CREATE INDEX share_uploads_file ON share_uploads (file_id);
CREATE INDEX share_uploads_thumb ON share_uploads (thumb_file_id);
