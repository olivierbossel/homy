-- Links to files and documents may let their visitors change them. Off unless the member who makes
-- the link asks for it, and off for every link made before.
ALTER TABLE file_shares ADD COLUMN allow_edit BOOLEAN NOT NULL DEFAULT false;
-- The name its creator gave the link, which visitors see, as for contacts and calendars. A `label`
-- (0187) was written as private: it still names the link for members, never for visitors.
ALTER TABLE file_shares ADD COLUMN title TEXT;
