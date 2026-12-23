-- Messages the assistant prepared to send: they leave only once their member confirms.
CREATE TABLE mail_outbox (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    connection_id UUID NOT NULL REFERENCES connections(id) ON DELETE CASCADE,
    to_addrs TEXT[] NOT NULL,
    cc_addrs TEXT[] NOT NULL DEFAULT '{}',
    subject TEXT NOT NULL,
    body TEXT NOT NULL,
    -- The Message-ID this answers, and the References chain.
    in_reply_to TEXT,
    references_ids TEXT,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'sending', 'sent', 'cancelled', 'failed')),
    error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    sent_at TIMESTAMPTZ
);

CREATE INDEX mail_outbox_member ON mail_outbox (household_id, user_id, status);
