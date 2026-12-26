-- How sharp the sharpest parts of a photo are (see homy_models::vision::sharpness); NULL when it
-- can't be told. `sharpness_kept`: a member keeps it although it is blurry.
ALTER TABLE photos ADD COLUMN sharpness REAL;
ALTER TABLE photos ADD COLUMN sharpness_kept BOOLEAN NOT NULL DEFAULT false;

-- People named by hand on a photo: no face was found, so there is no box and nothing to compare.
ALTER TABLE photo_faces ALTER COLUMN box DROP NOT NULL;
ALTER TABLE photo_faces ALTER COLUMN embedding DROP NOT NULL;
ALTER TABLE photo_faces ADD CONSTRAINT photo_faces_by_hand
    CHECK ((model = 'hand') = (box IS NULL) AND (model = 'hand') = (embedding IS NULL));

-- Faces without AI: members say who is in a photo. Still never a service.
ALTER TABLE ai_capabilities DROP CONSTRAINT ai_capabilities_check2;
ALTER TABLE ai_capabilities ADD CONSTRAINT ai_capabilities_faces_stay_here
    CHECK (capability <> 'faces' OR source IN ('simple', 'local', 'off'));
