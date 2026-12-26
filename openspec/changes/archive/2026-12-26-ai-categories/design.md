## Uses and tasks
One setting, `photo_vision`, covers three things analysis does to a photo (search, tags, documents).
Photos still record what did each of them under the same names (`PhotoTask`), so nothing is analysed
again after the update, and the Photos settings still turn each one off.

A model that does only part of it leaves the rest to the way without AI. An online service tags
photos and spots documents but can't index them, so the default model on this server keeps doing
the search by description.

## No "off" where the simple way is always there
Word search, transaction rules and exact QR-bills always work. For search, reading and sorting,
"without AI" is what turning the AI off means, so there is no second button that does the same. The
assistant has no way without AI: it only has "off".

## Order of defaults
The household's choice; the operator's provider if it is set up, for words only; the local model made
for it; without AI. Photos and scans never go to the operator's provider for these uses without a
choice. A document being read can still go to the provider that reads documents, as before.

## Two services for one scan
When the service for text and the one for reading are the same with the same model, the file is
read once. Otherwise the first transcribes each page, and the second only gets the text. The member's
monthly limit counts one document either way.

## Recommendations
They live in one place (`Capability::recommended`) and reach the client with the settings: OpenAI for
photos and search, Claude for documents, sorting and the assistant, with a smaller model for sorting.
