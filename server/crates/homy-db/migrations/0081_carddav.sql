-- CardDAV: contacts keep their resource name and the last card a client sent, Apple group cards
-- are kept per book, and every change is logged for sync tokens and ETags.
ALTER TABLE contacts
    ADD COLUMN dav_name TEXT,
    ADD COLUMN vcard TEXT;
UPDATE contacts SET dav_name = id::text || '.vcf';
ALTER TABLE contacts ALTER COLUMN dav_name SET NOT NULL;
CREATE UNIQUE INDEX contacts_book_name ON contacts (address_book_id, dav_name);

-- Contacts made in Homy are named after their id.
CREATE FUNCTION contact_dav_name() RETURNS trigger AS $$
BEGIN
    IF NEW.dav_name IS NULL THEN
        NEW.dav_name := NEW.id::text || '.vcf';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER contacts_dav_name BEFORE INSERT ON contacts
    FOR EACH ROW EXECUTE FUNCTION contact_dav_name();

-- Apple group cards (X-ADDRESSBOOKSERVER-KIND:group). Members are the book's contacts that have
-- the group's name among their groups (`contacts.tags`), so they are not stored here.
CREATE TABLE contact_group_cards (
    id              UUID PRIMARY KEY,
    household_id    UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    address_book_id UUID NOT NULL REFERENCES address_books(id) ON DELETE CASCADE,
    uid             TEXT NOT NULL,
    dav_name        TEXT NOT NULL,
    name            TEXT NOT NULL,
    vcard           TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (address_book_id, dav_name),
    UNIQUE (address_book_id, uid)
);
CREATE TRIGGER contact_group_cards_updated BEFORE UPDATE ON contact_group_cards
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- What changed in each address book. No foreign key: rows of a deleted book are logged while it
-- goes, and removed with it by `books::delete`.
CREATE TABLE address_book_changes (
    seq             BIGSERIAL PRIMARY KEY,
    address_book_id UUID NOT NULL,
    dav_name        TEXT NOT NULL,
    changed_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX address_book_changes_name ON address_book_changes (address_book_id, dav_name, seq);
CREATE INDEX address_book_changes_seq ON address_book_changes (address_book_id, seq);

-- Existing contacts start with an ETag.
INSERT INTO address_book_changes (address_book_id, dav_name)
SELECT address_book_id, dav_name FROM contacts ORDER BY created_at;

CREATE FUNCTION log_card_change() RETURNS trigger AS $$
BEGIN
    IF TG_OP IN ('UPDATE', 'DELETE') THEN
        INSERT INTO address_book_changes (address_book_id, dav_name)
        VALUES (OLD.address_book_id, OLD.dav_name);
    END IF;
    IF TG_OP IN ('INSERT', 'UPDATE') AND (TG_OP = 'INSERT'
            OR NEW.address_book_id <> OLD.address_book_id OR NEW.dav_name <> OLD.dav_name) THEN
        INSERT INTO address_book_changes (address_book_id, dav_name)
        VALUES (NEW.address_book_id, NEW.dav_name);
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER contacts_changes AFTER INSERT OR UPDATE OR DELETE ON contacts
    FOR EACH ROW EXECUTE FUNCTION log_card_change();
CREATE TRIGGER contact_group_cards_changes AFTER INSERT OR UPDATE OR DELETE ON contact_group_cards
    FOR EACH ROW EXECUTE FUNCTION log_card_change();

-- A contact joining or leaving a group (or a book) changes that group card's member list.
CREATE FUNCTION log_group_membership() RETURNS trigger AS $$
BEGIN
    IF TG_OP IN ('UPDATE', 'DELETE') THEN
        IF TG_OP = 'DELETE' OR NEW.tags IS DISTINCT FROM OLD.tags
                OR NEW.address_book_id <> OLD.address_book_id OR NEW.uid <> OLD.uid THEN
            INSERT INTO address_book_changes (address_book_id, dav_name)
            SELECT g.address_book_id, g.dav_name FROM contact_group_cards g
            WHERE g.address_book_id = OLD.address_book_id AND g.name = ANY(OLD.tags);
        END IF;
    END IF;
    IF TG_OP = 'INSERT' OR (TG_OP = 'UPDATE' AND (NEW.tags IS DISTINCT FROM OLD.tags
            OR NEW.address_book_id <> OLD.address_book_id OR NEW.uid <> OLD.uid)) THEN
        INSERT INTO address_book_changes (address_book_id, dav_name)
        SELECT g.address_book_id, g.dav_name FROM contact_group_cards g
        WHERE g.address_book_id = NEW.address_book_id AND g.name = ANY(NEW.tags);
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER contacts_group_changes AFTER INSERT OR UPDATE OR DELETE ON contacts
    FOR EACH ROW EXECUTE FUNCTION log_group_membership();
