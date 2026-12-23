-- Invoices, Subscriptions, Budget and Accounts become one app, Money. It stays off where all
-- four were off; the old ids leave the lists.
UPDATE households SET disabled_apps =
    (SELECT coalesce(array_agg(a), '{}') FROM unnest(disabled_apps) a
      WHERE a NOT IN ('invoices', 'subscriptions', 'budget', 'accounts'))
    || CASE WHEN disabled_apps @> ARRAY['invoices', 'subscriptions', 'budget', 'accounts']
            THEN ARRAY['money'] ELSE '{}'::text[] END;

UPDATE household_members SET disabled_apps =
    (SELECT coalesce(array_agg(a), '{}') FROM unnest(disabled_apps) a
      WHERE a NOT IN ('invoices', 'subscriptions', 'budget', 'accounts'))
    || CASE WHEN disabled_apps @> ARRAY['invoices', 'subscriptions', 'budget', 'accounts']
            THEN ARRAY['money'] ELSE '{}'::text[] END;

-- Accounts live in a space: NULL is the Family space, a member's id their own. Transactions and
-- balances follow their account.
ALTER TABLE accounts ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE SET NULL;
CREATE INDEX accounts_owner ON accounts (household_id, owner_id);

-- The balance the bank states on a given day. The latest one is the account's balance; it is
-- never derived from transactions.
CREATE TABLE account_balances (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    as_of DATE NOT NULL,
    balance_minor BIGINT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('statement', 'manual', 'opening')),
    source_document_id UUID REFERENCES documents(id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (account_id, as_of)
);
CREATE INDEX account_balances_latest ON account_balances (account_id, as_of DESC);

-- Existing accounts keep the balance they showed until now, as of their last transaction.
INSERT INTO account_balances (id, household_id, account_id, as_of, balance_minor, source)
SELECT gen_random_uuid(), a.household_id, a.id,
       coalesce((SELECT max(booked_on) FROM transactions t WHERE t.account_id = a.id),
                a.opening_date, a.created_at::date),
       a.opening_balance_minor
         + coalesce((SELECT sum(amount_minor) FROM transactions t WHERE t.account_id = a.id), 0),
       'opening'
  FROM accounts a;

-- Recurring charges use the same categories as transactions and the budget.
ALTER TABLE subscriptions ADD COLUMN category_id UUID REFERENCES categories(id) ON DELETE SET NULL;
UPDATE subscriptions s SET category_id = c.id
  FROM categories c
 WHERE c.household_id = s.household_id AND c.kind = 'expense'
   AND s.category <> '' AND (lower(c.name) = lower(s.category) OR c.key = lower(s.category));
