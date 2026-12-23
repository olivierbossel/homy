-- Documents are read by one reader (local OCR, the household's AI) and searched passage by passage.

-- Reading text in scans and photos is its own AI capability: a local OCR model, a provider or off.
ALTER TABLE ai_capabilities DROP CONSTRAINT ai_capabilities_capability_check;
ALTER TABLE ai_capabilities ADD CONSTRAINT ai_capabilities_capability_check CHECK (capability IN
    ('chat', 'embeddings', 'photo_search', 'photo_tags', 'photo_captions', 'photo_documents', 'faces',
     'document_text'));

-- What the reader found (kind, issuer, amounts, …), kept for later suggestions.
ALTER TABLE documents ADD COLUMN reading JSONB;

-- Passages of a document's text, each searchable by words and by meaning.
CREATE TABLE document_chunks (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- 1-based page of a PDF or a multi-page scan; NULL when the file has no pages.
    page INT,
    ord INT NOT NULL,
    text TEXT NOT NULL,
    search tsvector GENERATED ALWAYS AS (to_tsvector('simple', text)) STORED,
    embedding vector,
    embed_model TEXT,
    UNIQUE (document_id, ord)
);
CREATE INDEX document_chunks_household ON document_chunks (household_id);
CREATE INDEX document_chunks_search ON document_chunks USING GIN (search);

-- One vector per document is replaced by one per passage.
ALTER TABLE documents DROP COLUMN embedding;
ALTER TABLE documents DROP COLUMN embed_model;

-- Cut the documents already read into passages (no AI reading: `reindex`).
INSERT INTO jobs (id, household_id, kind, payload, max_attempts)
SELECT gen_random_uuid(), d.household_id, 'document.index',
       jsonb_build_object('document_id', d.id, 'reindex', true), 5
FROM documents d
WHERE d.status = 'indexed' AND d.content_text <> '';
