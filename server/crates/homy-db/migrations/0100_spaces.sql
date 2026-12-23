-- Spaces: every item lives in exactly one. A household has one Family space (every member), one
-- personal space per member, and shared spaces of chosen members (`space_members`).
CREATE TABLE spaces (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id  UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    kind          TEXT NOT NULL CHECK (kind IN ('family', 'personal', 'shared')),
    -- Shared spaces only; Family and personal spaces are named by the client.
    name          TEXT,
    -- Personal spaces only: whose it is.
    owner_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_by    UUID REFERENCES users(id) ON DELETE SET NULL,
    -- A personal space whose member left: kept, hidden, until the owner moves or deletes its items.
    archived_at   TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((kind = 'shared') = (name IS NOT NULL))
);
CREATE UNIQUE INDEX spaces_family ON spaces (household_id) WHERE kind = 'family';
CREATE UNIQUE INDEX spaces_personal ON spaces (household_id, owner_user_id) WHERE kind = 'personal';
CREATE INDEX spaces_household ON spaces (household_id);

CREATE TABLE space_members (
    space_id UUID NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
    user_id  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role     TEXT NOT NULL DEFAULT 'edit' CHECK (role IN ('edit', 'read')),
    added_by UUID REFERENCES users(id) ON DELETE SET NULL,
    added_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (space_id, user_id)
);
CREATE INDEX space_members_user ON space_members (user_id);

-- The kind of a space, for ordering Family first and telling private items apart in queries.
CREATE FUNCTION space_kind(s UUID) RETURNS TEXT LANGUAGE sql STABLE AS
    $$ SELECT kind FROM spaces WHERE id = s $$;

-- A space id, or NULL for the Family space: for code that treats Family apart.
CREATE FUNCTION private_space(s UUID) RETURNS UUID LANGUAGE sql STABLE AS
    $$ SELECT CASE WHEN space_kind(s) = 'family' THEN NULL ELSE s END $$;

-- Whether a member sees a space (without supervision, which needs the member's role).
CREATE FUNCTION space_visible_to(s UUID, u UUID) RETURNS BOOLEAN LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT 1 FROM spaces x WHERE x.id = s AND x.archived_at IS NULL
                   AND (x.kind = 'family' OR x.owner_user_id = u
                        OR EXISTS (SELECT 1 FROM space_members m WHERE m.space_id = x.id AND m.user_id = u)))
$$;

-- Every household gets its Family space, every member their personal space.
CREATE FUNCTION spaces_for_household() RETURNS trigger AS $$
BEGIN
    INSERT INTO spaces (household_id, kind) VALUES (NEW.id, 'family') ON CONFLICT DO NOTHING;
    RETURN NEW;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER households_space AFTER INSERT ON households
    FOR EACH ROW EXECUTE FUNCTION spaces_for_household();

CREATE FUNCTION spaces_for_member() RETURNS trigger AS $$
BEGIN
    -- A member coming back gets their archived space back.
    UPDATE spaces SET archived_at = NULL, owner_user_id = NEW.user_id
     WHERE household_id = NEW.household_id AND kind = 'personal'
       AND owner_user_id = NEW.user_id;
    IF NOT FOUND THEN
        INSERT INTO spaces (household_id, kind, owner_user_id, created_by)
        VALUES (NEW.household_id, 'personal', NEW.user_id, NEW.user_id);
    END IF;
    RETURN NEW;
END $$ LANGUAGE plpgsql;
CREATE TRIGGER household_members_space AFTER INSERT ON household_members
    FOR EACH ROW EXECUTE FUNCTION spaces_for_member();

INSERT INTO spaces (household_id, kind) SELECT id, 'family' FROM households;
INSERT INTO spaces (household_id, kind, owner_user_id, created_by)
SELECT household_id, 'personal', user_id, user_id FROM household_members;

-- Items of people who are no longer members still need a personal space: an archived one.
CREATE FUNCTION spaces_personal_of(h UUID, u UUID) RETURNS UUID AS $$
DECLARE s UUID;
BEGIN
    IF u IS NULL THEN
        SELECT id INTO s FROM spaces WHERE household_id = h AND kind = 'family';
        RETURN s;
    END IF;
    SELECT id INTO s FROM spaces WHERE household_id = h AND kind = 'personal' AND owner_user_id = u;
    IF s IS NULL THEN
        INSERT INTO spaces (household_id, kind, owner_user_id, created_by, archived_at)
        VALUES (h, 'personal', u, u, now()) RETURNING id INTO s;
    END IF;
    RETURN s;
END $$ LANGUAGE plpgsql;

-- Move every item table from owner_id (NULL = Family) to space_id, keeping today's visibility.
DO $$
DECLARE t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['files', 'documents', 'folders', 'events', 'shopping_lists',
        'inbox_items', 'photos', 'albums', 'storage_imports', 'calendars', 'accounts',
        'money_goals', 'address_books', 'contacts']
    LOOP
        EXECUTE format('ALTER TABLE %I ADD COLUMN space_id UUID REFERENCES spaces(id)', t);
        EXECUTE format('ALTER TABLE %I ADD COLUMN IF NOT EXISTS created_by UUID
                        REFERENCES users(id) ON DELETE SET NULL', t);
        EXECUTE format('UPDATE %I SET space_id = spaces_personal_of(household_id, owner_id),
                        created_by = coalesce(created_by, owner_id)', t);
    END LOOP;
    FOREACH t IN ARRAY ARRAY['invoices', 'subscriptions']
    LOOP
        EXECUTE format('ALTER TABLE %I ADD COLUMN space_id UUID REFERENCES spaces(id)', t);
        EXECUTE format('UPDATE %I SET space_id = spaces_personal_of(household_id, NULL)', t);
    END LOOP;
    FOREACH t IN ARRAY ARRAY['files', 'documents', 'folders', 'events', 'shopping_lists',
        'inbox_items', 'photos', 'albums', 'storage_imports', 'calendars', 'accounts',
        'money_goals', 'address_books', 'contacts', 'invoices', 'subscriptions']
    LOOP
        EXECUTE format('ALTER TABLE %I ALTER COLUMN space_id SET NOT NULL', t);
        EXECUTE format('CREATE INDEX %I ON %I (household_id, space_id)', t || '_space', t);
    END LOOP;
END $$;

-- An insert that names no space puts the item in Family, as a NULL owner did.
CREATE FUNCTION default_family_space() RETURNS trigger AS $$
BEGIN
    IF NEW.space_id IS NULL THEN
        SELECT id INTO NEW.space_id FROM spaces WHERE household_id = NEW.household_id AND kind = 'family';
    END IF;
    RETURN NEW;
END $$ LANGUAGE plpgsql;
DO $$
DECLARE t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['files', 'documents', 'folders', 'events', 'shopping_lists',
        'inbox_items', 'photos', 'albums', 'storage_imports', 'calendars', 'accounts',
        'money_goals', 'address_books', 'contacts', 'invoices', 'subscriptions']
    LOOP
        EXECUTE format('CREATE TRIGGER %I BEFORE INSERT ON %I
                        FOR EACH ROW EXECUTE FUNCTION default_family_space()', t || '_space', t);
    END LOOP;
END $$;

-- One default calendar and one default address book per space.
DROP INDEX calendars_one_default;
CREATE UNIQUE INDEX calendars_one_default ON calendars (space_id) WHERE is_default;
DROP INDEX address_books_one_default;
CREATE UNIQUE INDEX address_books_one_default ON address_books (space_id) WHERE is_default;

-- A child's upload waiting for a guardian may be meant for Family or for a shared space.
ALTER TABLE documents ADD COLUMN requested_space_id UUID REFERENCES spaces(id) ON DELETE SET NULL;
ALTER TABLE photos    ADD COLUMN requested_space_id UUID REFERENCES spaces(id) ON DELETE SET NULL;

DO $$
DECLARE t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['files', 'documents', 'folders', 'events', 'shopping_lists',
        'inbox_items', 'photos', 'albums', 'storage_imports', 'calendars', 'accounts',
        'money_goals', 'address_books', 'contacts']
    LOOP
        EXECUTE format('ALTER TABLE %I DROP COLUMN owner_id', t);
    END LOOP;
END $$;
DROP FUNCTION spaces_personal_of(UUID, UUID);
