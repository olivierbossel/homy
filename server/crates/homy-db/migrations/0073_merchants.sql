-- Companies the household pays: one per payee, whatever the wording on the bank line, the bill or
-- the document.
CREATE TABLE merchants (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    -- The normalised name it is found by, and other names merged into it.
    key TEXT NOT NULL CHECK (key <> ''),
    aliases TEXT[] NOT NULL DEFAULT '{}',
    category_id UUID REFERENCES categories(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX merchants_key ON merchants (household_id, key);

ALTER TABLE transactions ADD COLUMN merchant_id UUID REFERENCES merchants(id) ON DELETE SET NULL;
ALTER TABLE invoices ADD COLUMN merchant_id UUID REFERENCES merchants(id) ON DELETE SET NULL;
ALTER TABLE subscriptions ADD COLUMN merchant_id UUID REFERENCES merchants(id) ON DELETE SET NULL;
ALTER TABLE documents ADD COLUMN merchant_id UUID REFERENCES merchants(id) ON DELETE SET NULL;
CREATE INDEX transactions_merchant ON transactions (merchant_id) WHERE merchant_id IS NOT NULL;
CREATE INDEX invoices_merchant ON invoices (merchant_id) WHERE merchant_id IS NOT NULL;
CREATE INDEX subscriptions_merchant ON subscriptions (merchant_id) WHERE merchant_id IS NOT NULL;
CREATE INDEX documents_merchant ON documents (merchant_id) WHERE merchant_id IS NOT NULL;

-- A category set on a company applies to its transactions.
ALTER TABLE transactions DROP CONSTRAINT IF EXISTS transactions_categorized_by_check;
ALTER TABLE transactions ADD CONSTRAINT transactions_categorized_by_check
    CHECK (categorized_by IN ('rule', 'ai', 'user', 'merchant'));

-- The payment that settled a bill, and whether Homy found it. A match undone isn't made again.
ALTER TABLE invoices ADD COLUMN paid_transaction_id UUID REFERENCES transactions(id) ON DELETE SET NULL;
ALTER TABLE invoices ADD COLUMN paid_by TEXT CHECK (paid_by IN ('member', 'auto'));
ALTER TABLE invoices ADD COLUMN unmatched UUID[] NOT NULL DEFAULT '{}';
CREATE UNIQUE INDEX invoices_paid_transaction ON invoices (paid_transaction_id)
    WHERE paid_transaction_id IS NOT NULL;

-- Link what is already there.
INSERT INTO jobs (id, household_id, kind, payload, max_attempts)
SELECT gen_random_uuid(), h.id, 'merchants.link', '{}', 3 FROM households h;
