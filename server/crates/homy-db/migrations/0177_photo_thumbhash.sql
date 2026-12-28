-- A photo in about 25 bytes (ThumbHash, as base64): the blur shown until the photo is there.
ALTER TABLE photos ADD COLUMN thumbhash TEXT;
