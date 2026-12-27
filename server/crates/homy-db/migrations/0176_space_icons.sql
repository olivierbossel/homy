-- Spaces are told apart by their icon alone: colors belong to calendars and address books.

-- The icon the fewest spaces of a household have. `users` is Family's; `group` and `lock`, the old
-- defaults, look too much like it or like each other to be given out.
CREATE FUNCTION space_free_icon(h UUID) RETURNS TEXT LANGUAGE sql STABLE AS $$
    SELECT i.name
      FROM unnest(ARRAY['heart', 'star', 'home', 'book', 'gift', 'plane', 'briefcase', 'paw', 'baby'])
           WITH ORDINALITY AS i(name, rank)
     ORDER BY (SELECT count(*) FROM spaces s
                WHERE s.household_id = h AND s.icon = i.name AND s.archived_at IS NULL), i.rank
     LIMIT 1
$$;

CREATE OR REPLACE FUNCTION space_default_look() RETURNS trigger AS $$
BEGIN
    NEW.icon := coalesce(NEW.icon, CASE NEW.kind WHEN 'family' THEN 'users'
                                   ELSE space_free_icon(NEW.household_id) END);
    RETURN NEW;
END $$ LANGUAGE plpgsql;

-- Spaces still on an old default, one by one so that each sees the icons taken before it; shared
-- spaces first, as more people see them.
DO $$
DECLARE s RECORD;
BEGIN
    FOR s IN SELECT id, household_id FROM spaces
             WHERE (kind = 'shared' AND icon = 'group') OR (kind = 'personal' AND icon = 'lock')
             ORDER BY household_id, archived_at IS NOT NULL, kind = 'personal', created_at, id
    LOOP
        UPDATE spaces SET icon = space_free_icon(s.household_id) WHERE id = s.id;
    END LOOP;
END $$;

ALTER TABLE spaces DROP COLUMN color;
DROP FUNCTION space_free_color(UUID);
DROP FUNCTION space_default_icon(TEXT);
