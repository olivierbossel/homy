-- How long this server takes to read a bill with a language model, measured once it is downloaded.
ALTER TABLE ai_models ADD COLUMN read_ms INTEGER;
