-- Each member selects the spaces every app shows. The focus space is gone, and everyone starts again
-- from the default: no row means their own space and Family.
DELETE FROM space_views;
ALTER TABLE space_views DROP COLUMN hidden, DROP COLUMN focus,
    ADD COLUMN selected uuid[] NOT NULL;
