-- A member who keeps out of face recognition: their person stays (linked to them) without faces,
-- with one averaged face signature, so new faces that match it are dropped instead of stored.
ALTER TABLE people
    ADD COLUMN opted_out BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN signature vector,
    ADD COLUMN signature_model TEXT;

-- One person per member: a member linked to several keeps the oldest link.
UPDATE people p SET user_id = NULL
WHERE user_id IS NOT NULL AND EXISTS (
    SELECT 1 FROM people o
    WHERE o.household_id = p.household_id AND o.user_id = p.user_id
      AND (o.created_at, o.id) < (p.created_at, p.id));
CREATE UNIQUE INDEX people_member ON people (household_id, user_id) WHERE user_id IS NOT NULL;
