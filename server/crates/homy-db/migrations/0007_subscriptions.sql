CREATE TABLE subscriptions (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    amount_minor BIGINT NOT NULL CHECK (amount_minor >= 0),
    currency TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    interval TEXT NOT NULL CHECK (interval IN ('week', 'month', 'quarter', 'year')),
    interval_count INT NOT NULL DEFAULT 1 CHECK (interval_count BETWEEN 1 AND 52),
    anchor_date DATE NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'cancelled')),
    notice_days INT CHECK (notice_days BETWEEN 0 AND 730),
    ends_on DATE,
    category TEXT NOT NULL DEFAULT '',
    url TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX subscriptions_household_status ON subscriptions (household_id, status);
CREATE INDEX subscriptions_name_trgm ON subscriptions USING GIN (name gin_trgm_ops);
CREATE TRIGGER subscriptions_updated BEFORE UPDATE ON subscriptions FOR EACH ROW EXECUTE FUNCTION set_updated_at();
