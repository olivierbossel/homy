-- What a member calls a link, to tell several links to the same item apart. Visitors never see it.
ALTER TABLE file_shares ADD COLUMN label TEXT;
