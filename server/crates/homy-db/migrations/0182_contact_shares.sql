-- Contacts: links that let anyone holding them see one or several address books, without an
-- account. As for `file_shares`, the token is kept as a hash (to find the link) and sealed with
-- the server key (so its creator can copy it again).

CREATE TABLE contact_shares (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- The books' names when the link was made, for the list once they are gone.
    name TEXT NOT NULL,
    token_hash BYTEA NOT NULL UNIQUE,
    token_sealed BYTEA NOT NULL,
    expires_at TIMESTAMPTZ,
    password_hash TEXT,
    -- Visitors may save the contacts as vCard files.
    allow_download BOOLEAN NOT NULL DEFAULT true,
    -- Notes are often private: visitors get them only when the creator says so.
    include_notes BOOLEAN NOT NULL DEFAULT false,
    -- `active`, `pending` (a child's link, waiting for a guardian) or `refused`.
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'pending', 'refused')),
    revoked_at TIMESTAMPTZ,
    views INTEGER NOT NULL DEFAULT 0,
    last_viewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX contact_shares_creator ON contact_shares (household_id, created_by);

CREATE TABLE contact_share_books (
    share_id UUID NOT NULL REFERENCES contact_shares(id) ON DELETE CASCADE,
    address_book_id UUID NOT NULL REFERENCES address_books(id) ON DELETE CASCADE,
    PRIMARY KEY (share_id, address_book_id)
);
CREATE INDEX contact_share_books_book ON contact_share_books (address_book_id);
