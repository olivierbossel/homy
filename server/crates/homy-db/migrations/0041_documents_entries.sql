-- A document can be the source of an entry in another app, as invoices already can: a receipt of
-- a transaction, a contract of a subscription, a letter of an appointment. Deleting the document
-- keeps the entry.
ALTER TABLE transactions ADD COLUMN document_id UUID REFERENCES documents(id) ON DELETE SET NULL;
ALTER TABLE subscriptions ADD COLUMN document_id UUID REFERENCES documents(id) ON DELETE SET NULL;
-- A plain column: the Calendar app reworks `events` in its own migrations.
ALTER TABLE events ADD COLUMN document_id UUID REFERENCES documents(id) ON DELETE SET NULL;

CREATE INDEX transactions_document ON transactions (document_id) WHERE document_id IS NOT NULL;
CREATE INDEX subscriptions_document ON subscriptions (document_id) WHERE document_id IS NOT NULL;

-- Entries a member said no to (`bill`, `expense`, `subscription`, `event`): not suggested again.
ALTER TABLE documents ADD COLUMN dismissed_entries TEXT[] NOT NULL DEFAULT '{}';
