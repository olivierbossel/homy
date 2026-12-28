-- The earlier versions of files members edit. They hang off the file row, not off the document or the
-- photo it belongs to: they stay with it through the Trash, a restore and a move to another app.
CREATE TABLE file_versions (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- The current file.
    of_file_id UUID NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    -- What it was; who made it and when are on its own row.
    file_id UUID NOT NULL UNIQUE REFERENCES files(id) ON DELETE CASCADE,
    -- The file as it was before the first edit: kept as long as the file itself.
    is_original BOOLEAN NOT NULL,
    -- Only this member sees it: a crop may have removed something from their photo.
    private_to UUID REFERENCES users(id) ON DELETE CASCADE,
    replaced_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (of_file_id <> file_id)
);
CREATE INDEX file_versions_of ON file_versions (of_file_id, replaced_at DESC);
CREATE INDEX file_versions_age ON file_versions (replaced_at) WHERE NOT is_original;

-- Versions are always in the space of their file, whatever moves it.
CREATE FUNCTION file_versions_follow() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE files SET space_id = NEW.space_id
     WHERE id IN (SELECT file_id FROM file_versions WHERE of_file_id = NEW.id)
       AND space_id IS DISTINCT FROM NEW.space_id;
    RETURN NULL;
END $$;
CREATE TRIGGER files_versions_follow AFTER UPDATE OF space_id ON files
    FOR EACH ROW WHEN (OLD.space_id IS DISTINCT FROM NEW.space_id)
    EXECUTE FUNCTION file_versions_follow();
