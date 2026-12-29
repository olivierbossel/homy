-- What a member is told in their Inbox until they say "Got it": something shared with them, a space
-- they were added to, a task given to them.
CREATE TABLE inbox_notices (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('shared', 'space', 'task')),
    -- Who did it.
    by_user UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- What it is about: an item as `POST /spaces/share` names it, `space` or `task`.
    item_kind TEXT NOT NULL,
    item_id UUID NOT NULL,
    -- The space it is in now, for what is shared and for the space itself.
    space_id UUID REFERENCES spaces(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- The same thing is told once: again, it comes back at the top.
    UNIQUE (user_id, kind, item_kind, item_id)
);
CREATE INDEX inbox_notices_member ON inbox_notices (household_id, user_id, created_at DESC);
