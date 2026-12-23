-- Compressed storage: a photo or video re-encoded keeps what its original was, so a phone that
-- sends the same original again is still recognised, and how it was compressed.
ALTER TABLE photos
    ADD COLUMN original_sha256 TEXT,
    ADD COLUMN original_size BIGINT,
    -- `{"format": …, "saved": bytes}`, or `{"kept": "larger"}` when compressing didn't help.
    ADD COLUMN compression JSONB;
CREATE INDEX photos_original_sha ON photos (household_id, original_sha256)
    WHERE original_sha256 IS NOT NULL;
