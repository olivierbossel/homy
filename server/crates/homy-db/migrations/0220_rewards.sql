-- Rewards: what each member can win and has won. Pocket money, until now a part of Chores, is its money.

-- What doing it wins: an amount (`reward_minor`) or something in words (`reward_prize`), never both.
ALTER TABLE chores
    ADD COLUMN reward_prize TEXT CHECK (length(trim(reward_prize)) > 0),
    ADD CHECK (reward_prize IS NULL OR reward_minor = 0);

ALTER TABLE todo_tasks
    ADD COLUMN reward_minor BIGINT CHECK (reward_minor > 0),
    ADD COLUMN reward_prize TEXT CHECK (length(trim(reward_prize)) > 0),
    -- Who offers it.
    ADD COLUMN reward_by UUID REFERENCES users(id) ON DELETE SET NULL,
    ADD CHECK (reward_minor IS NULL OR reward_prize IS NULL),
    ADD CHECK (parent_id IS NULL OR (reward_minor IS NULL AND reward_prize IS NULL));

-- What is offered for something else than one chore or one task.
CREATE TABLE rewards (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- challenge: something to do, in words, `target` times.
    -- streak: `chore_id` done `target` periods in a row, again and again.
    -- family: `target` chores done together (of `chore_id`, or any), or what a parent says is reached.
    kind         TEXT NOT NULL CHECK (kind IN ('challenge', 'streak', 'family')),
    -- Empty for a streak: it has the title of its chore.
    title        TEXT NOT NULL DEFAULT '',
    -- Who can win it; NULL means anyone (challenge, streak) or everyone (family).
    user_id      UUID REFERENCES users(id) ON DELETE CASCADE,
    amount_minor BIGINT CHECK (amount_minor > 0),
    prize        TEXT CHECK (length(trim(prize)) > 0),
    target       INT CHECK (target BETWEEN 1 AND 1000),
    chore_id     UUID REFERENCES chores(id) ON DELETE CASCADE,
    starts_on    DATE NOT NULL,
    ends_on      DATE,
    created_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Ended by who offers it, or reached (family).
    closed_at    TIMESTAMPTZ,
    CHECK ((amount_minor IS NULL) <> (prize IS NULL)),
    CHECK (kind = 'streak' OR length(trim(title)) > 0),
    CHECK (kind <> 'streak' OR (chore_id IS NOT NULL AND target >= 2)),
    CHECK (kind <> 'challenge' OR (chore_id IS NULL AND target IS NOT NULL)),
    CHECK (kind <> 'family' OR user_id IS NULL)
);
CREATE INDEX rewards_open ON rewards (household_id) WHERE closed_at IS NULL;

-- How far a member is with a challenge.
CREATE TABLE reward_progress (
    reward_id    UUID NOT NULL REFERENCES rewards(id) ON DELETE CASCADE,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    count        INT NOT NULL CHECK (count >= 0),
    PRIMARY KEY (reward_id, user_id)
);

-- What was won, whatever it was for. The title and the prize are as they were then.
CREATE TABLE reward_wins (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    source       TEXT NOT NULL CHECK (source IN ('chore', 'todo', 'challenge', 'streak', 'family')),
    -- The chore, the task or the reward. It may be gone.
    source_id    UUID NOT NULL,
    -- Which time: the chore's period, the number of the streak, else empty.
    occurrence   TEXT NOT NULL DEFAULT '',
    title        TEXT NOT NULL,
    amount_minor BIGINT CHECK (amount_minor > 0),
    prize        TEXT,
    -- pending (waiting for a parent), won, rejected, or taken_back.
    status       TEXT NOT NULL CHECK (status IN ('pending', 'won', 'rejected', 'taken_back')),
    offered_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    decided_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    -- When a prize in words was handed over.
    given_at     TIMESTAMPTZ,
    won_on       DATE NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((amount_minor IS NULL) <> (prize IS NULL)),
    -- Nothing is won twice.
    UNIQUE (user_id, source, source_id, occurrence)
);
CREATE INDEX reward_wins_member ON reward_wins (household_id, user_id, created_at DESC);
CREATE INDEX reward_wins_pending ON reward_wins (household_id) WHERE status = 'pending';

-- The chores paid until now.
INSERT INTO reward_wins (id, household_id, user_id, source, source_id, occurrence, title, amount_minor,
                         status, offered_by, decided_by, won_on, created_at)
SELECT gen_random_uuid(), e.household_id, e.user_id, 'chore', k.chore_id, k.period::text,
       coalesce(nullif(trim(e.note), ''), c.title), e.amount_minor, 'won', c.created_by, k.decided_by,
       e.on_date, e.created_at
FROM pocket_entries e
JOIN chore_completions k ON k.id = e.completion_id
JOIN chores c ON c.id = k.chore_id
WHERE e.kind = 'reward' AND e.amount_minor > 0;

ALTER TABLE pocket_entries ADD COLUMN win_id UUID UNIQUE REFERENCES reward_wins(id) ON DELETE SET NULL;
UPDATE pocket_entries e SET win_id = w.id
FROM chore_completions k, reward_wins w
WHERE k.id = e.completion_id AND w.source = 'chore' AND w.source_id = k.chore_id
  AND w.occurrence = k.period::text AND w.user_id = e.user_id;
ALTER TABLE pocket_entries DROP COLUMN completion_id;

-- Who had no Chores had no pocket money either: they turn Rewards on when they want it.
UPDATE households SET disabled_apps = array_append(disabled_apps, 'rewards')
WHERE 'chores' = ANY (disabled_apps);
UPDATE household_members SET disabled_apps = array_append(disabled_apps, 'rewards')
WHERE 'chores' = ANY (disabled_apps);

-- "You won…"
ALTER TABLE inbox_notices DROP CONSTRAINT inbox_notices_kind_check;
ALTER TABLE inbox_notices ADD CHECK (kind IN ('shared', 'space', 'task', 'reward'));
