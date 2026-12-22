CREATE TABLE accounts (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    kind TEXT NOT NULL DEFAULT 'checking'
        CHECK (kind IN ('checking', 'savings', 'credit_card', 'cash', 'investment', 'loan')),
    institution TEXT NOT NULL DEFAULT '',
    iban TEXT NOT NULL DEFAULT '',
    currency TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    opening_balance_minor BIGINT NOT NULL DEFAULT 0,
    opening_date DATE,
    archived BOOLEAN NOT NULL DEFAULT false,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX accounts_household ON accounts (household_id);
CREATE TRIGGER accounts_updated BEFORE UPDATE ON accounts FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE categories (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    kind TEXT NOT NULL CHECK (kind IN ('expense', 'income', 'transfer')),
    -- Stable key of a default category (translated by clients); cleared on rename.
    key TEXT,
    color TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX categories_household_name ON categories (household_id, lower(name));

CREATE TABLE category_rules (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    pattern TEXT NOT NULL CHECK (length(pattern) > 1 AND pattern = lower(pattern)),
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX category_rules_household_pattern ON category_rules (household_id, pattern);

CREATE TABLE transactions (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    booked_on DATE NOT NULL,
    amount_minor BIGINT NOT NULL,
    currency TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    description TEXT NOT NULL DEFAULT '',
    payee TEXT NOT NULL DEFAULT '',
    category_id UUID REFERENCES categories(id) ON DELETE SET NULL,
    categorized_by TEXT CHECK (categorized_by IN ('rule', 'ai', 'user')),
    notes TEXT NOT NULL DEFAULT '',
    transfer_id UUID,
    import_hash TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX transactions_account_hash ON transactions (account_id, import_hash);
CREATE INDEX transactions_household_date ON transactions (household_id, booked_on DESC);
CREATE INDEX transactions_household_category ON transactions (household_id, category_id);
CREATE INDEX transactions_payee_trgm ON transactions USING GIN (payee gin_trgm_ops);
CREATE TRIGGER transactions_updated BEFORE UPDATE ON transactions FOR EACH ROW EXECUTE FUNCTION set_updated_at();
