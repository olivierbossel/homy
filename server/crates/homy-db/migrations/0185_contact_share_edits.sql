-- Links to address books may let their visitors add, change and delete contacts. Off unless the
-- member who makes the link asks for it, and off for every link made before.
ALTER TABLE contact_shares ADD COLUMN allow_edit BOOLEAN NOT NULL DEFAULT false;
-- The name its creator gave the link, in place of the books' names.
ALTER TABLE contact_shares ADD COLUMN title TEXT;
