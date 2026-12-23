-- What a bank statement picked up from an email did: the account, movements and balance.
ALTER TABLE mailbox_messages ADD COLUMN statements JSONB NOT NULL DEFAULT '[]';
