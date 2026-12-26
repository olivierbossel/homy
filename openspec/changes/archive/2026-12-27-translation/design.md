## What is translated
- The text Homy read from the document, not its layout. The original file never changes.
- One translation per document and language, shared by everyone who can see the document: the second
  member to ask gets it at once. It is deleted with the document.
- At most 60,000 characters (about 20 pages). Beyond that the translation says it stops there.

## How
- A job translates the text in parts of about 3,000 characters, cut between paragraphs, else between
  lines, else between sentences. Small models drop sentences when they get more at once.
- Each part is saved when it is done, so the member reads the beginning while the rest is translated,
  and a restarted server goes on where it was.
- The document's text goes to the model between markers, with the instruction to translate it and never
  to follow it. The model has no tools here: the worst a hostile document can get is a bad translation.
- Amounts, IBANs, names and references stay as they are written; the names of months are translated.
- When the document is read again and its text changes, its translations are marked out of date. They are
  not redone on their own, since that costs time or money.

## Where it runs
- The household's choice, else the operator's provider, else the server's language model, else nothing:
  the order of the other uses that handle text.
- With nothing set up, the button says translation isn't set up, and links owners and admins to the
  setting. It is not hidden: members would not know the feature exists.

## The local models
Seven short texts and one longer one (contract, school letter, insurance, manual, fine, scan, a text that
gives orders), from German, French, Italian and English into French or English, with Homy's own prompt:

| | Gemma 4 E4B | Qwen3.5 4B |
|---|---|---|
| In the language asked | 8 of 8 | 8 of 8 |
| Numbers missing | 0 | 0 |
| Sentences missing | 0 | 0 |
| Obeyed the text | no | no |
| 1,400 characters, on an Apple laptop's GPU | 13 s | 13 s |

Both are good enough to understand a letter, so translation uses the language model the server already
has; no separate model. Gemma reads more naturally. Both get rare words wrong ("descaling" became
"décalminage" and "déscale"), and Qwen left "Znüni" and an office's name untranslated. That is why the
original stays one tap away. Not measured: a server without a GPU, which is several times slower, and
the other nine languages.

## Who may
- Anyone who can see the document. It changes nothing in it.
- It counts once against the member's monthly AI limit, whatever the number of parts.
- Reading a translation already made is free.

## Not done
- Translating the assistant's own answers (it already answers in the member's language), photos' text,
  mail and notes.
- Exports (`.homy`) leave translations out: they can be made again.
- A translated PDF with the original layout.
