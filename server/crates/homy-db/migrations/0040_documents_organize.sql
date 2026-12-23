-- Documents file themselves: after reading, a document goes into the folder its kind calls for
-- (created when missing), unless a member chose its folder. What a member chose is never
-- overridden, and an automatic move can be undone.
ALTER TABLE documents
    -- A member chose the folder (at upload, by moving it, or by undoing an automatic move).
    ADD COLUMN folder_set_by_member BOOLEAN NOT NULL DEFAULT false,
    -- A member chose the tags: automatic tags are no longer added.
    ADD COLUMN tags_set_by_member BOOLEAN NOT NULL DEFAULT false,
    -- Filed automatically (undo puts it back outside any folder).
    ADD COLUMN auto_filed BOOLEAN NOT NULL DEFAULT false;

-- Documents already in a folder or with tags keep them as they are.
UPDATE documents SET folder_set_by_member = true WHERE folder_id IS NOT NULL;
UPDATE documents SET tags_set_by_member = true WHERE cardinality(tags) > 0;

CREATE INDEX folders_parent_name ON folders (household_id, parent_id, lower(name));
