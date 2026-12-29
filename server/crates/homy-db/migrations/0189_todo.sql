-- Todo: lists of tasks. Only the list has a space; its sections, tasks and comments follow it.
CREATE TABLE todo_lists (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    space_id UUID NOT NULL REFERENCES spaces(id),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX todo_lists_space ON todo_lists (household_id, space_id);
CREATE TRIGGER todo_lists_updated BEFORE UPDATE ON todo_lists FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER todo_lists_space BEFORE INSERT ON todo_lists FOR EACH ROW EXECUTE FUNCTION default_family_space();

CREATE TABLE todo_sections (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    list_id UUID NOT NULL REFERENCES todo_lists(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    position INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX todo_sections_list ON todo_sections (list_id, position);

CREATE TABLE todo_tasks (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    list_id UUID NOT NULL REFERENCES todo_lists(id) ON DELETE CASCADE,
    -- NULL: in no section. Sub-tasks have none: they are where their task is.
    section_id UUID REFERENCES todo_sections(id) ON DELETE SET NULL,
    -- The task this is a sub-task of (one level, kept by the server).
    parent_id UUID REFERENCES todo_tasks(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT NOT NULL DEFAULT '',
    important BOOLEAN NOT NULL DEFAULT false,
    assignee_id UUID REFERENCES users(id) ON DELETE SET NULL,
    -- A day of the calendar and a time on the clock, wherever the member is.
    due_date DATE,
    due_time TIME,
    position INT NOT NULL DEFAULT 0,
    -- Sub-tasks completed with their task have the very same moment, so that undoing opens them again.
    completed_at TIMESTAMPTZ,
    completed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (due_time IS NULL OR due_date IS NOT NULL)
);
CREATE INDEX todo_tasks_list ON todo_tasks (list_id, position);
CREATE INDEX todo_tasks_parent ON todo_tasks (parent_id) WHERE parent_id IS NOT NULL;
CREATE INDEX todo_tasks_assignee ON todo_tasks (household_id, assignee_id) WHERE completed_at IS NULL;
CREATE TRIGGER todo_tasks_updated BEFORE UPDATE ON todo_tasks FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE todo_comments (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    task_id UUID NOT NULL REFERENCES todo_tasks(id) ON DELETE CASCADE,
    -- NULL: someone who isn't there any more.
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    body TEXT NOT NULL CHECK (length(trim(body)) > 0),
    edited_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX todo_comments_task ON todo_comments (task_id, created_at);

-- Guests only have Calendar and Shopping.
UPDATE household_members SET disabled_apps = array_append(disabled_apps, 'todo') WHERE profile = 'guest';

-- Whether a member sees the lists of a space: the same rule as the server's `spaces::access`, and they
-- have the app.
CREATE FUNCTION todo_sees(space UUID, member UUID) RETURNS BOOLEAN AS $$
    SELECT EXISTS (
        SELECT 1 FROM spaces s
        JOIN household_members m ON m.household_id = s.household_id AND m.user_id = member
        WHERE s.id = space AND NOT 'todo' = ANY (m.disabled_apps) AND (
            s.kind = 'family'
            OR (s.kind = 'personal' AND (
                s.owner_user_id = member
                OR (m.role IN ('owner', 'admin') AND EXISTS (
                    SELECT 1 FROM household_members k
                    WHERE k.household_id = s.household_id AND k.user_id = s.owner_user_id
                      AND k.profile = 'child'))))
            OR EXISTS (SELECT 1 FROM space_members sm WHERE sm.space_id = s.id AND sm.user_id = member)));
$$ LANGUAGE sql STABLE;

-- A task is never left to someone who no longer sees it, however that came.
CREATE FUNCTION todo_unassign_moved() RETURNS trigger AS $$
BEGIN
    UPDATE todo_tasks SET assignee_id = NULL
    WHERE list_id = NEW.id AND assignee_id IS NOT NULL AND NOT todo_sees(NEW.space_id, assignee_id);
    RETURN NULL;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER todo_lists_moved AFTER UPDATE OF space_id ON todo_lists
    FOR EACH ROW WHEN (OLD.space_id IS DISTINCT FROM NEW.space_id) EXECUTE FUNCTION todo_unassign_moved();

CREATE FUNCTION todo_unassign_left_space() RETURNS trigger AS $$
BEGIN
    UPDATE todo_tasks t SET assignee_id = NULL FROM todo_lists l
    WHERE l.id = t.list_id AND l.space_id = OLD.space_id AND t.assignee_id = OLD.user_id;
    RETURN NULL;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER todo_space_left AFTER DELETE ON space_members
    FOR EACH ROW EXECUTE FUNCTION todo_unassign_left_space();

CREATE FUNCTION todo_unassign_left_household() RETURNS trigger AS $$
BEGIN
    UPDATE todo_tasks SET assignee_id = NULL
    WHERE household_id = OLD.household_id AND assignee_id = OLD.user_id;
    RETURN NULL;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER todo_household_left AFTER DELETE ON household_members
    FOR EACH ROW EXECUTE FUNCTION todo_unassign_left_household();
