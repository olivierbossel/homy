-- A full-size JPEG to show photos browsers can't display (HEIC/HEIF); the original is kept.
ALTER TABLE photos ADD COLUMN preview_file_id UUID REFERENCES files(id) ON DELETE SET NULL;
