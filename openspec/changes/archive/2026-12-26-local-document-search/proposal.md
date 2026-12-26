## Why
Without a service, a new household searches its documents by words only and gets nothing from a bill
unless it carries a Swiss QR code in a photo. Both can be done well enough on the server. Also, when
the search model changes, documents embedded by the previous one silently drop to word search.

## What Changes
- A text model (Multilingual E5 small, 135 MB, MIT) downloads by itself with the other default
  models and searches documents by meaning, across languages.
- A search only returns documents that are about it. Before, any search by meaning returned the 50
  nearest ones.
- When the model that searches changes, the passages are embedded again in the background.
- Without AI, simple rules (French and English) suggest a document's kind, sender, dates, amount,
  currency, IBAN and QR reference. They are marked as guesses and nothing acts on them by itself.

## Impact
- Specs: `ai`, `documents`, `inbox`.
- Code: `homy-models` (`embed.rs`, catalog), `homy-core/src/{ai,models,reader,reading_rules}.rs`,
  `apps/documents/{mod,meaning,filing}.rs`, the Inbox page and the AI settings' texts.
- New crates: `tokenizers`, `regex`. No migration.
- An installation whose operator set up a search model embeds, with it, the documents that have no
  vector of that model yet: with an online one, their text is sent there, as for new documents.
