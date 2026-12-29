-- The confidence (1 to 100) from which a member's incoming documents are accepted without them.
-- NULL: every document waits for their answer.
ALTER TABLE household_members
    ADD COLUMN inbox_accept_from SMALLINT CHECK (inbox_accept_from BETWEEN 1 AND 100);

-- What the member changed before accepting, as a FileRequest, and whether Homy accepted it by itself.
ALTER TABLE inbox_items
    ADD COLUMN edits JSONB,
    ADD COLUMN accepted_by_homy BOOLEAN NOT NULL DEFAULT false;
