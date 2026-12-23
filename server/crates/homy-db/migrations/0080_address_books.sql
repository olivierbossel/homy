-- Address books: every contact belongs to one. A book is the Family's (owner_id NULL) or a
-- member's. Shaped like `calendars`; the external columns are used by external address books.
CREATE TABLE address_books (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_id     UUID REFERENCES users(id) ON DELETE CASCADE,
    name         TEXT NOT NULL CHECK (length(trim(name)) > 0),
    color        TEXT NOT NULL DEFAULT 'blue',
    source       TEXT NOT NULL DEFAULT 'local'
        CHECK (source IN ('local', 'carddav', 'google', 'microsoft')),
    agent_access TEXT NOT NULL DEFAULT 'read' CHECK (agent_access IN ('none', 'read', 'write')),
    is_default   BOOLEAN NOT NULL DEFAULT false,
    position     INT NOT NULL DEFAULT 0,
    created_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    account_id   UUID REFERENCES calendar_accounts(id) ON DELETE CASCADE,
    remote_id    TEXT,
    read_only    BOOLEAN NOT NULL DEFAULT false,
    synced_at    TIMESTAMPTZ,
    sync_error   TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX address_books_household ON address_books (household_id, owner_id);
CREATE UNIQUE INDEX address_books_one_default ON address_books
    (household_id, coalesce(owner_id, '00000000-0000-0000-0000-000000000000'::uuid))
    WHERE is_default;
CREATE UNIQUE INDEX address_books_remote ON address_books (account_id, remote_id)
    WHERE account_id IS NOT NULL;
CREATE TRIGGER address_books_updated BEFORE UPDATE ON address_books
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Books a member hides from their own view.
CREATE TABLE address_book_hidden (
    address_book_id UUID NOT NULL REFERENCES address_books(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (address_book_id, user_id)
);

-- Existing contacts were the household's: they go to the Family default book. Agents could only
-- read them, so it stays readable to agents.
INSERT INTO address_books (id, household_id, owner_id, name, agent_access, is_default)
SELECT gen_random_uuid(), h.id, NULL, 'Family', 'read', true FROM households h;

ALTER TABLE contacts
    ADD COLUMN address_book_id UUID REFERENCES address_books(id) ON DELETE CASCADE,
    -- Always the book's owner, so the space rules apply to contacts unchanged.
    ADD COLUMN owner_id UUID REFERENCES users(id) ON DELETE CASCADE;
UPDATE contacts c SET address_book_id = b.id FROM address_books b
WHERE b.household_id = c.household_id AND b.is_default AND b.owner_id IS NULL;
ALTER TABLE contacts ALTER COLUMN address_book_id SET NOT NULL;

DROP INDEX contacts_household_uid;
CREATE UNIQUE INDEX contacts_book_uid ON contacts (address_book_id, uid);
CREATE INDEX contacts_book ON contacts (address_book_id);

-- The standard fields. `name` stays the display name (vCard FN).
ALTER TABLE contacts
    ADD COLUMN prefix TEXT NOT NULL DEFAULT '',
    ADD COLUMN given_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN middle_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN family_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN suffix TEXT NOT NULL DEFAULT '',
    ADD COLUMN nickname TEXT NOT NULL DEFAULT '',
    ADD COLUMN phonetic_given TEXT NOT NULL DEFAULT '',
    ADD COLUMN phonetic_family TEXT NOT NULL DEFAULT '',
    ADD COLUMN job_title TEXT NOT NULL DEFAULT '',
    ADD COLUMN department TEXT NOT NULL DEFAULT '',
    -- Labeled lists, first item preferred: [{label, value}].
    ADD COLUMN email_list JSONB NOT NULL DEFAULT '[]',
    ADD COLUMN phone_list JSONB NOT NULL DEFAULT '[]',
    ADD COLUMN urls JSONB NOT NULL DEFAULT '[]',
    -- [{label, street, locality, region, postal_code, country}]
    ADD COLUMN addresses JSONB NOT NULL DEFAULT '[]',
    -- Messaging and social profiles: [{label, service, value}]
    ADD COLUMN ims JSONB NOT NULL DEFAULT '[]',
    -- [{label, name, contact_id}]
    ADD COLUMN related JSONB NOT NULL DEFAULT '[]',
    -- [{label, date}]; year 1604 means no year.
    ADD COLUMN dates JSONB NOT NULL DEFAULT '[]',
    -- The household member this contact is.
    ADD COLUMN user_id UUID REFERENCES users(id) ON DELETE SET NULL;

UPDATE contacts SET
    email_list = (SELECT coalesce(jsonb_agg(jsonb_build_object('label', '', 'value', e) ORDER BY n), '[]')
                  FROM unnest(emails) WITH ORDINALITY AS t(e, n)),
    phone_list = (SELECT coalesce(jsonb_agg(jsonb_build_object('label', '', 'value', p) ORDER BY n), '[]')
                  FROM unnest(phones) WITH ORDINALITY AS t(p, n)),
    addresses = CASE WHEN trim(address) = '' THEN '[]'::jsonb
                ELSE jsonb_build_array(jsonb_build_object('label', '', 'street', address,
                     'locality', '', 'region', '', 'postal_code', '', 'country', '')) END;

ALTER TABLE contacts DROP COLUMN emails, DROP COLUMN phones, DROP COLUMN address;
ALTER TABLE contacts RENAME COLUMN email_list TO emails;
ALTER TABLE contacts RENAME COLUMN phone_list TO phones;
CREATE UNIQUE INDEX contacts_book_user ON contacts (address_book_id, user_id) WHERE user_id IS NOT NULL;
CREATE INDEX contacts_owner ON contacts (household_id, owner_id);

-- One photo per contact: a square JPEG, at most 512 px.
CREATE TABLE contact_photos (
    contact_id UUID PRIMARY KEY REFERENCES contacts(id) ON DELETE CASCADE,
    bytes      BYTEA NOT NULL,
    etag       TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
