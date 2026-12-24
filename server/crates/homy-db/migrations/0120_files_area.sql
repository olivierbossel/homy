-- The Files area: plain folders and files of any type in each space (`<space>/Files/…`), and
-- the Trash: Files items deleted by a member, and photos and documents deleted from Files.

CREATE TABLE drive_folders (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    space_id UUID NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
    parent_id UUID REFERENCES drive_folders(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- In the Trash since then; its content goes with it.
    deleted_at TIMESTAMPTZ,
    deleted_by UUID REFERENCES users(id) ON DELETE SET NULL,
    -- A Documents folder or an album put in the Trash from Files, so Restore makes it again
    -- (`{"kind": "documents", "parent_id": …}`, `{"kind": "album", "parent_id": …}`).
    origin JSONB
);
CREATE INDEX drive_folders_household ON drive_folders (household_id, space_id);
CREATE INDEX drive_folders_parent ON drive_folders (parent_id);
CREATE TRIGGER drive_folders_updated BEFORE UPDATE ON drive_folders
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE drive_files (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    space_id UUID NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
    folder_id UUID REFERENCES drive_folders(id) ON DELETE CASCADE,
    file_id UUID NOT NULL REFERENCES files(id),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    deleted_by UUID REFERENCES users(id) ON DELETE SET NULL,
    -- A photo or document put in the Trash from Files: what it was, so Restore brings it back
    -- (`{"kind": "photo", "album_id": …}`, `{"kind": "document", "folder_id": …, "title": …}`).
    origin JSONB
);
CREATE INDEX drive_files_household ON drive_files (household_id, space_id);
CREATE INDEX drive_files_folder ON drive_files (folder_id);
CREATE INDEX drive_files_file ON drive_files (file_id);
CREATE INDEX drive_trash ON drive_files (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE TRIGGER drive_files_updated BEFORE UPDATE ON drive_files
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
