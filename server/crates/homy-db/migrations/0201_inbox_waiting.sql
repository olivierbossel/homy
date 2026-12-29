-- What else waits in the Inbox: suggestions a member doesn't want, and documents just read that
-- could give a bill, an expense, a subscription or an event.

CREATE TABLE ignored_suggestions (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- In lower case, as the suggestions compare it.
    payee TEXT NOT NULL,
    currency TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (household_id, user_id, payee, currency)
);

-- When the reading found something to add elsewhere; NULL once all of it is answered. Documents read
-- before this stay NULL, so that they don't fill the Inbox.
ALTER TABLE documents ADD COLUMN suggested_at TIMESTAMPTZ;
CREATE INDEX documents_suggested ON documents (household_id, suggested_at)
    WHERE suggested_at IS NOT NULL;
