-- What is kept of the face of a member who keeps out of face recognition, one per face model: faces
-- only compare with faces of the same model, so after a change of model the new one learns its own.
CREATE TABLE people_signatures (
    person_id UUID NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    model     TEXT NOT NULL,
    signature vector NOT NULL,
    -- How many faces it is the average of.
    faces     INTEGER NOT NULL,
    PRIMARY KEY (person_id, model)
);
INSERT INTO people_signatures (person_id, model, signature, faces)
SELECT id, signature_model, signature, 1 FROM people
WHERE signature IS NOT NULL AND signature_model IS NOT NULL;
ALTER TABLE people DROP COLUMN signature, DROP COLUMN signature_model;

ALTER TABLE photo_faces
    -- A member took the face from its person: it is no one known, and joins nobody by itself.
    ADD COLUMN unassigned BOOLEAN NOT NULL DEFAULT false,
    -- Found while the library was still to be read again with a new model: grouped once it is.
    ADD COLUMN waiting    BOOLEAN NOT NULL DEFAULT false;
