-- Albums inside albums (`Trips › 2026 › 12`), and the album a photo is filed in: its home, which
-- is its folder on connected storages. A photo can be in many albums but has one home.
ALTER TABLE albums ADD COLUMN parent_id UUID REFERENCES albums(id) ON DELETE SET NULL;
CREATE INDEX albums_parent ON albums (parent_id);

ALTER TABLE photos ADD COLUMN home_album_id UUID REFERENCES albums(id) ON DELETE SET NULL;
-- A pattern such as `%year/%month` still to apply under the home album, once the photo's date is
-- read from its EXIF.
ALTER TABLE photos ADD COLUMN home_pattern TEXT;
CREATE INDEX photos_home_album ON photos (home_album_id) WHERE home_album_id IS NOT NULL;
