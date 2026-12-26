-- Each space has a color and an icon, the same for everyone who sees it, so members tell at a
-- glance which space an item is in. The names are those of `homy-core/src/palette.rs`.
ALTER TABLE spaces ADD COLUMN color TEXT;
ALTER TABLE spaces ADD COLUMN icon TEXT;

-- The color the fewest spaces of a household have, in an order that keeps the first ones apart.
CREATE FUNCTION space_free_color(h UUID) RETURNS TEXT LANGUAGE sql STABLE AS $$
    SELECT c.name
      FROM unnest(ARRAY['blue', 'violet', 'green', 'orange', 'pink', 'teal', 'amber', 'red'])
           WITH ORDINALITY AS c(name, rank)
     ORDER BY (SELECT count(*) FROM spaces s
                WHERE s.household_id = h AND s.color = c.name AND s.archived_at IS NULL), c.rank
     LIMIT 1
$$;

CREATE FUNCTION space_default_icon(kind TEXT) RETURNS TEXT LANGUAGE sql IMMUTABLE AS $$
    SELECT CASE kind WHEN 'family' THEN 'users' WHEN 'personal' THEN 'lock' ELSE 'group' END
$$;

-- Existing spaces: Family first, then in the order they were made, so each sees the colors taken
-- before it.
DO $$
DECLARE s RECORD;
BEGIN
    FOR s IN SELECT id, household_id, kind FROM spaces
             ORDER BY household_id, archived_at IS NOT NULL,
                      CASE kind WHEN 'family' THEN 0 WHEN 'personal' THEN 1 ELSE 2 END,
                      created_at, id
    LOOP
        UPDATE spaces SET color = space_free_color(s.household_id), icon = space_default_icon(s.kind)
         WHERE id = s.id;
    END LOOP;
END $$;

ALTER TABLE spaces ALTER COLUMN color SET NOT NULL;
ALTER TABLE spaces ALTER COLUMN icon SET NOT NULL;
ALTER TABLE spaces ADD CONSTRAINT spaces_color CHECK (color IN
    ('violet', 'blue', 'teal', 'green', 'amber', 'orange', 'red', 'pink'));
ALTER TABLE spaces ADD CONSTRAINT spaces_icon CHECK (icon IN
    ('users', 'group', 'lock', 'home', 'heart', 'gift', 'baby', 'plane', 'briefcase', 'paw',
     'book', 'star'));

-- Spaces are made by the server and by triggers: one that names no color or icon gets defaults.
CREATE FUNCTION space_default_look() RETURNS trigger AS $$
BEGIN
    NEW.color := coalesce(NEW.color, space_free_color(NEW.household_id));
    NEW.icon := coalesce(NEW.icon, space_default_icon(NEW.kind));
    RETURN NEW;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER spaces_look BEFORE INSERT ON spaces
    FOR EACH ROW EXECUTE FUNCTION space_default_look();
