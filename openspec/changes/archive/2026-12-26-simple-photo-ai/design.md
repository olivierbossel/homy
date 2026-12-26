## Decisions
- **A guess doesn't act.** The simple check writes `photos.document_guess`, not `document_kind`:
  the latter hides photos from events and sends phone photos to the Inbox. "Keep as photo" is
  remembered, so analysing again doesn't ask again.
- **How a page is found.** The image is cut into cells; paper cells are bright, flat and nearly
  grey, and printed ones switch between ink and paper many times. The largest patch of paper must
  cover 12% of the image, be 20% printed and fill 76% of its convex outline. The outline is what
  separates paper from snow, sky and trees. Sparse pages (little text) are missed.
- **Descriptions are made when shown**, not stored: names, language and places change. Sentences an
  AI already wrote stay.
- **Photo search off** now means no search by words. Households that had it off keep the word
  search they had: they move to simple.
- **Local or online** follows the provider's address, for the grouping only.

## Later
A small classifier for things and animals, so tags don't need the 606 MB model.
