-- What a member allowed an agent: deleting is a choice of its own. Agents already connected were
-- allowed to add and change things, and told they can't delete.
ALTER TABLE oauth_grants ADD COLUMN can_delete BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE oauth_grants ADD CHECK (can_write OR NOT can_delete);
