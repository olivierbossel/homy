-- The text of a document in another language, one per document and language. `parts` is the text as it
-- was when the translation was asked for, cut in parts; `done` holds those already translated.
CREATE TABLE document_translations (
    id           UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    document_id  UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    lang         TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'ready', 'failed')),
    parts        TEXT[] NOT NULL,
    done         TEXT[] NOT NULL DEFAULT '{}',
    -- md5 of the document's text: another one now means the translation is out of date.
    source       TEXT NOT NULL,
    -- The document is longer than what is translated.
    cut          BOOLEAN NOT NULL DEFAULT false,
    requested_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (document_id, lang)
);
CREATE INDEX document_translations_household ON document_translations (household_id);
