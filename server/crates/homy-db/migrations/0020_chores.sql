-- Chores and pocket money.

CREATE TABLE chores (
    id            UUID PRIMARY KEY,
    household_id  UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    -- Who does it; NULL means anyone.
    assignee_id   UUID REFERENCES users(id) ON DELETE SET NULL,
    -- Paid into the doer's pocket money once a guardian approves (children only).
    reward_minor  BIGINT NOT NULL DEFAULT 0 CHECK (reward_minor >= 0),
    -- once, daily or weekly.
    repeats       TEXT NOT NULL DEFAULT 'weekly' CHECK (repeats IN ('once', 'daily', 'weekly')),
    archived      BOOLEAN NOT NULL DEFAULT false,
    created_by    UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX chores_household ON chores (household_id) WHERE NOT archived;

-- One per chore and period (the day, the week's Monday, or 'epoch' for one-off chores).
CREATE TABLE chore_completions (
    id           UUID PRIMARY KEY,
    chore_id     UUID NOT NULL REFERENCES chores(id) ON DELETE CASCADE,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    period       DATE NOT NULL,
    done_by      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- pending (waiting for a guardian), approved, or rejected.
    status       TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'rejected')),
    decided_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (chore_id, period)
);
CREATE INDEX chore_completions_pending ON chore_completions (household_id) WHERE status = 'pending';

-- Pocket money: a member's balance is the sum of their entries.
CREATE TABLE pocket_entries (
    id            UUID PRIMARY KEY,
    household_id  UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    amount_minor  BIGINT NOT NULL,
    -- allowance, reward, gift, spend or adjust.
    kind          TEXT NOT NULL CHECK (kind IN ('allowance', 'reward', 'gift', 'spend', 'adjust')),
    note          TEXT NOT NULL DEFAULT '',
    on_date       DATE NOT NULL,
    completion_id UUID UNIQUE REFERENCES chore_completions(id) ON DELETE SET NULL,
    created_by    UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX pocket_entries_member ON pocket_entries (household_id, user_id, on_date DESC);

-- A regular allowance, paid on `next_on` and then every week or month.
CREATE TABLE allowances (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    every        TEXT NOT NULL CHECK (every IN ('week', 'month')),
    next_on      DATE NOT NULL,
    PRIMARY KEY (household_id, user_id)
);
