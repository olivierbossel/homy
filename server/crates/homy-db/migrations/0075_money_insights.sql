-- Money insights: a balance to stay above per account, and what each member was told about.

ALTER TABLE accounts ADD COLUMN low_balance_minor BIGINT;

-- One row per alert (or monthly review) and member: sent to their chats, or dismissed.
CREATE TABLE money_notices (
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    sent_at TIMESTAMPTZ,
    dismissed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (household_id, user_id, key)
);
