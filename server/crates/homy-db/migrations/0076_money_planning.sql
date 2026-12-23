-- Money planning: savings goals, and expenses shared between members.

CREATE TABLE money_goals (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- The member whose own goal it is; NULL for a Family goal.
    owner_id UUID REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    target_minor BIGINT NOT NULL CHECK (target_minor > 0),
    currency TEXT NOT NULL,
    target_date DATE,
    -- The account the money is kept in: its balance is the progress.
    account_id UUID REFERENCES accounts(id) ON DELETE SET NULL,
    -- Without an account: what the member says is saved.
    saved_minor BIGINT NOT NULL DEFAULT 0,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX money_goals_household ON money_goals (household_id);

-- Who paid what for the others; a settlement is a payment from one member to another.
CREATE TABLE shared_expenses (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    kind TEXT NOT NULL DEFAULT 'expense' CHECK (kind IN ('expense', 'settlement')),
    description TEXT NOT NULL DEFAULT '',
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    currency TEXT NOT NULL,
    booked_on DATE NOT NULL,
    paid_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    transaction_id UUID REFERENCES transactions(id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX shared_expenses_household ON shared_expenses (household_id, booked_on DESC);

CREATE TABLE shared_expense_shares (
    expense_id UUID NOT NULL REFERENCES shared_expenses(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    share_minor BIGINT NOT NULL CHECK (share_minor >= 0),
    PRIMARY KEY (expense_id, user_id)
);
