CREATE TABLE shopping_lists (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    position INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX shopping_lists_household ON shopping_lists (household_id, position);
CREATE TRIGGER shopping_lists_updated BEFORE UPDATE ON shopping_lists FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE shopping_items (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    list_id UUID NOT NULL REFERENCES shopping_lists(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    name_key TEXT NOT NULL,
    quantity TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    aisle TEXT NOT NULL DEFAULT 'other',
    checked BOOLEAN NOT NULL DEFAULT false,
    checked_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX shopping_items_list ON shopping_items (list_id, checked);
CREATE TRIGGER shopping_items_updated BEFORE UPDATE ON shopping_items FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE shopping_aisles (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name_key TEXT NOT NULL,
    aisle TEXT NOT NULL,
    PRIMARY KEY (household_id, name_key)
);

CREATE TABLE shopping_history (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name_key TEXT NOT NULL,
    name TEXT NOT NULL,
    times INT NOT NULL DEFAULT 1,
    last_bought TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (household_id, name_key)
);
