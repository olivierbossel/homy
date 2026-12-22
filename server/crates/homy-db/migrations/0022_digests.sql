-- A daily or weekly digest in the member's linked chats, per household.
ALTER TABLE household_members
    ADD COLUMN digest TEXT NOT NULL DEFAULT 'off' CHECK (digest IN ('off', 'daily', 'weekly')),
    ADD COLUMN digest_hour SMALLINT NOT NULL DEFAULT 7 CHECK (digest_hour BETWEEN 0 AND 23),
    -- ISO weekday: 1 = Monday … 7 = Sunday.
    ADD COLUMN digest_weekday SMALLINT NOT NULL DEFAULT 1 CHECK (digest_weekday BETWEEN 1 AND 7),
    -- The member's local day of the last digest; claims each digest once.
    ADD COLUMN digest_last_on DATE;
