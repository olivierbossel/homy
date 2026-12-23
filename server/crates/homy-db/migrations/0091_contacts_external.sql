-- External address books: books added from a member's connected account (CardDAV, Google,
-- Microsoft) sync both ways, like external calendars (0053).

-- The account a book comes from is a connection. Nothing set this column before.
UPDATE address_books SET account_id = NULL WHERE account_id IS NOT NULL;
ALTER TABLE address_books DROP CONSTRAINT address_books_account_id_fkey;
ALTER TABLE address_books ADD CONSTRAINT address_books_account_id_fkey
    FOREIGN KEY (account_id) REFERENCES connections(id) ON DELETE CASCADE;

-- Where each card is on the account (an href or a provider id) and its version there;
-- `remote_dirty` marks a Homy-side change still to send.
ALTER TABLE contacts
    ADD COLUMN remote_href TEXT,
    ADD COLUMN remote_etag TEXT,
    ADD COLUMN remote_dirty BOOLEAN NOT NULL DEFAULT false;
CREATE INDEX contacts_remote_dirty ON contacts (address_book_id) WHERE remote_dirty;

ALTER TABLE contact_group_cards
    ADD COLUMN remote_href TEXT,
    ADD COLUMN remote_etag TEXT;

-- Cards removed in Homy that the account still has.
CREATE TABLE contact_remote_deletes (
    address_book_id UUID NOT NULL REFERENCES address_books(id) ON DELETE CASCADE,
    remote_href     TEXT NOT NULL,
    remote_etag     TEXT,
    PRIMARY KEY (address_book_id, remote_href)
);

-- Changes made in Homy (the app, agents, phones over CardDAV) to a synced book are sent to the
-- account. The sync sets `homy.syncing` so what it writes isn't sent back.
CREATE FUNCTION mark_contact_remote_dirty() RETURNS trigger AS $$
DECLARE
    syncing BOOLEAN := coalesce(current_setting('homy.syncing', true), '') = 'on';
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF NOT syncing AND OLD.remote_href IS NOT NULL THEN
            INSERT INTO contact_remote_deletes (address_book_id, remote_href, remote_etag)
            SELECT OLD.address_book_id, OLD.remote_href, OLD.remote_etag
            WHERE EXISTS (SELECT 1 FROM address_books WHERE id = OLD.address_book_id)
            ON CONFLICT DO NOTHING;
        END IF;
        RETURN OLD;
    END IF;
    IF syncing THEN
        RETURN NEW;
    END IF;
    -- Moved out of a synced book: it goes away there.
    IF TG_OP = 'UPDATE' AND NEW.address_book_id <> OLD.address_book_id
       AND OLD.remote_href IS NOT NULL THEN
        INSERT INTO contact_remote_deletes (address_book_id, remote_href, remote_etag)
        VALUES (OLD.address_book_id, OLD.remote_href, OLD.remote_etag) ON CONFLICT DO NOTHING;
        NEW.remote_href := NULL;
        NEW.remote_etag := NULL;
    END IF;
    -- The sync's own bookkeeping isn't a change.
    IF TG_OP = 'UPDATE' AND NEW.remote_dirty IS DISTINCT FROM OLD.remote_dirty THEN
        RETURN NEW;
    END IF;
    IF EXISTS (SELECT 1 FROM address_books WHERE id = NEW.address_book_id AND account_id IS NOT NULL) THEN
        NEW.remote_dirty := true;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER contacts_remote_dirty_change BEFORE INSERT OR UPDATE ON contacts
    FOR EACH ROW EXECUTE FUNCTION mark_contact_remote_dirty();
CREATE TRIGGER contacts_remote_dirty_delete AFTER DELETE ON contacts
    FOR EACH ROW EXECUTE FUNCTION mark_contact_remote_dirty();

-- A new or removed photo changes the card.
CREATE FUNCTION mark_contact_photo_dirty() RETURNS trigger AS $$
BEGIN
    IF coalesce(current_setting('homy.syncing', true), '') <> 'on' THEN
        UPDATE contacts c SET remote_dirty = true
        FROM address_books b
        WHERE c.id = coalesce(NEW.contact_id, OLD.contact_id)
          AND b.id = c.address_book_id AND b.account_id IS NOT NULL;
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER contact_photos_remote_dirty AFTER INSERT OR UPDATE OR DELETE ON contact_photos
    FOR EACH ROW EXECUTE FUNCTION mark_contact_photo_dirty();
