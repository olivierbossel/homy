-- One budget per space: Family, a member's own, or a shared space each plan their own categories,
-- counted over the accounts of that space. Existing plans were the household's: they go to Family.
DO $$
DECLARE t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['budgets', 'budget_months', 'budget_items']
    LOOP
        EXECUTE format('ALTER TABLE %I ADD COLUMN space_id UUID REFERENCES spaces(id) ON DELETE CASCADE', t);
        EXECUTE format('UPDATE %I x SET space_id = s.id FROM spaces s
                        WHERE s.household_id = x.household_id AND s.kind = ''family''', t);
        EXECUTE format('ALTER TABLE %I ALTER COLUMN space_id SET NOT NULL', t);
    END LOOP;
END $$;

ALTER TABLE budgets DROP CONSTRAINT budgets_category_id_key;
ALTER TABLE budgets ADD CONSTRAINT budgets_space_category UNIQUE (space_id, category_id);
ALTER TABLE budget_months DROP CONSTRAINT budget_months_category_id_month_key;
ALTER TABLE budget_months ADD CONSTRAINT budget_months_space_category_month UNIQUE (space_id, category_id, month);
CREATE INDEX budget_items_space ON budget_items (space_id, category_id);

-- Who set a monthly or one-month amount (planned costs already say).
ALTER TABLE budgets ADD COLUMN created_by UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE budget_months ADD COLUMN created_by UUID REFERENCES users(id) ON DELETE SET NULL;
