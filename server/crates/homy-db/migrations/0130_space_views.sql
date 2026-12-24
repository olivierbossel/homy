-- What each member shows of their household's spaces (the space lens): the spaces they hide from
-- every list, and the focus space that scoped views (a budget, net worth) read. One row per member
-- and household; no row shows every visible space.
CREATE TABLE space_views (
    household_id uuid NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id      uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    hidden       uuid[] NOT NULL DEFAULT '{}',
    focus        uuid REFERENCES spaces(id) ON DELETE SET NULL,
    updated_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (household_id, user_id)
);
