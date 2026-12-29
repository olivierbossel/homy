-- Todo: tasks that repeat, messages in the member's chats, files, templates and public links.

-- A list others start from: it is in no list of lists, and holds no person, day or tick.
ALTER TABLE todo_lists ADD COLUMN template BOOLEAN NOT NULL DEFAULT false;

ALTER TABLE todo_tasks
    -- {"every": 2, "unit": "week", "from": "due"}: completing the task makes the next one.
    ADD COLUMN repeat JSONB,
    -- The day of the month a monthly or yearly task is due, also after a shorter month (31 January,
    -- 28 February, 31 March).
    ADD COLUMN repeat_day SMALLINT,
    -- The task that completing this one made, and the day it was given: opening this one again takes
    -- it back while it is still as it was made.
    ADD COLUMN next_id UUID REFERENCES todo_tasks(id) ON DELETE SET NULL,
    ADD COLUMN next_due DATE,
    ADD CHECK (repeat IS NULL OR (due_date IS NOT NULL AND parent_id IS NULL));
CREATE INDEX todo_tasks_due ON todo_tasks (due_date) WHERE completed_at IS NULL AND due_date IS NOT NULL;
CREATE INDEX todo_tasks_next ON todo_tasks (next_id) WHERE next_id IS NOT NULL;

-- Files and photos of a task. A task that repeats hands them on, so several tasks may hold one file.
CREATE TABLE todo_attachments (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    task_id UUID NOT NULL REFERENCES todo_tasks(id) ON DELETE CASCADE,
    file_id UUID NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX todo_attachments_task ON todo_attachments (task_id, created_at);
CREATE INDEX todo_attachments_file ON todo_attachments (file_id);

-- Whether the member's chats hear of their tasks: those due, given to them or commented on.
ALTER TABLE household_members ADD COLUMN todo_messages BOOLEAN NOT NULL DEFAULT true;

-- What to tell them within a minute; a row is taken before it is sent.
CREATE TABLE todo_notices (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    task_id UUID NOT NULL REFERENCES todo_tasks(id) ON DELETE CASCADE,
    -- NULL: the task was given to them.
    comment_id UUID REFERENCES todo_comments(id) ON DELETE CASCADE,
    -- Who gave it to them or wrote the comment.
    by_user UUID REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX todo_notices_user ON todo_notices (household_id, user_id);

-- The reminders sent, each once, unless the task is due at another time.
CREATE TABLE todo_reminders_sent (
    task_id UUID NOT NULL REFERENCES todo_tasks(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    due_at TIMESTAMP NOT NULL,
    PRIMARY KEY (task_id, user_id, due_at)
);

-- Links that let anyone holding them see one list, without an account, as `calendar_shares`.
CREATE TABLE todo_shares (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    list_id UUID REFERENCES todo_lists(id) ON DELETE SET NULL,
    -- The list's name when the link was made, for the page of links once it is gone.
    name TEXT NOT NULL,
    -- The name its creator gave the link, in place of the list's.
    title TEXT,
    token_hash BYTEA NOT NULL UNIQUE,
    token_sealed BYTEA NOT NULL,
    expires_at TIMESTAMPTZ,
    password_hash TEXT,
    -- Visitors see who does what, the descriptions, the comments and the files.
    include_details BOOLEAN NOT NULL DEFAULT false,
    -- Visitors may complete and add tasks.
    allow_edit BOOLEAN NOT NULL DEFAULT false,
    -- `active`, `pending` (a child's link, waiting for a guardian) or `refused`.
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'pending', 'refused')),
    revoked_at TIMESTAMPTZ,
    views INTEGER NOT NULL DEFAULT 0,
    last_viewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX todo_shares_creator ON todo_shares (household_id, created_by);
CREATE INDEX todo_shares_list ON todo_shares (list_id);
