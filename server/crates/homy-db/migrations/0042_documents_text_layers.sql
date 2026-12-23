-- Scans made before Homy marked its PDFs get their text layer in the background: each PDF
-- document is checked once.
ALTER TABLE documents ADD COLUMN text_layer_checked BOOLEAN NOT NULL DEFAULT false;
