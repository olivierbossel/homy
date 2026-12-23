-- What is left over (or overspent) in a category carries into the next month, from this month on;
-- NULL: no rollover.
ALTER TABLE budgets ADD COLUMN rollover_since DATE;

-- A different amount for one month instead of the category's monthly amount.
CREATE TABLE budget_months (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    month DATE NOT NULL CHECK (extract(day FROM month) = 1),
    amount_minor BIGINT NOT NULL CHECK (amount_minor >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (category_id, month)
);
CREATE INDEX budget_months_household ON budget_months (household_id, month);

-- A cost that isn't monthly: once (a trip, a repair) or every year (the car insurance), planned
-- in the month it is due, or spread over the months before it.
CREATE TABLE budget_items (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    -- The month it is due (for a yearly one, its first time).
    month DATE NOT NULL CHECK (extract(day FROM month) = 1),
    repeat TEXT NOT NULL DEFAULT 'once' CHECK (repeat IN ('once', 'yearly')),
    spread BOOLEAN NOT NULL DEFAULT false,
    -- The first month it counts in: the month it was planned when spread, else its due month.
    starts DATE NOT NULL CHECK (extract(day FROM starts) = 1),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX budget_items_household ON budget_items (household_id, category_id);
