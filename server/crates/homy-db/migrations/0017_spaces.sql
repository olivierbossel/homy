-- Personal spaces: an item with an owner is private to that member (and, for a child, to the
-- owner and admins); NULL means the shared Family space. Everything that exists stays Family.
ALTER TABLE files          ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE documents      ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE folders        ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE events         ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE shopping_lists ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE inbox_items    ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;

-- The inbox is personal: items belong to whoever sent them.
UPDATE inbox_items SET owner_id = created_by WHERE status <> 'filed';
UPDATE files f SET owner_id = i.owner_id FROM inbox_items i
 WHERE i.file_id = f.id AND i.owner_id IS NOT NULL;

CREATE INDEX files_owner          ON files (household_id, owner_id);
CREATE INDEX documents_owner      ON documents (household_id, owner_id);
CREATE INDEX folders_owner        ON folders (household_id, owner_id);
CREATE INDEX events_owner         ON events (household_id, owner_id);
CREATE INDEX shopping_lists_owner ON shopping_lists (household_id, owner_id);
CREATE INDEX inbox_items_owner    ON inbox_items (household_id, owner_id);

-- The private calendar feed is per member: their events plus the Family's.
ALTER TABLE calendar_feeds DROP CONSTRAINT calendar_feeds_pkey;
ALTER TABLE calendar_feeds ADD COLUMN user_id UUID REFERENCES users(id) ON DELETE CASCADE;
UPDATE calendar_feeds c SET user_id = (
    SELECT m.user_id FROM household_members m
    WHERE m.household_id = c.household_id AND m.role = 'owner' ORDER BY m.joined_at LIMIT 1
);
DELETE FROM calendar_feeds WHERE user_id IS NULL;
ALTER TABLE calendar_feeds ALTER COLUMN user_id SET NOT NULL;
ALTER TABLE calendar_feeds ADD PRIMARY KEY (household_id, user_id);
