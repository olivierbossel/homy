-- Videos and Live Photos in Photos. A Live Photo is a still with a short motion video; a video
-- gets a poster (its thumbnail and preview) and, when browsers can't play it (HEVC), an H.264 copy.
ALTER TABLE photos ADD COLUMN kind TEXT NOT NULL DEFAULT 'photo'
    CHECK (kind IN ('photo', 'video', 'live'));
ALTER TABLE photos ADD COLUMN duration_ms INT;
ALTER TABLE photos ADD COLUMN motion_file_id UUID REFERENCES files(id) ON DELETE SET NULL;
ALTER TABLE photos ADD COLUMN video_file_id UUID REFERENCES files(id) ON DELETE SET NULL;
