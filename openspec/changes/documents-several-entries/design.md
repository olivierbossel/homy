## Decisions
- **No migration.** `documents.dismissed_entries` already lists what isn't suggested any more.
  It now holds keys (`event:1`) as well as whole kinds (`event`). Adding a suggestion records its
  key there too, so "settled" covers both dismissed and added.
- **Keys are positions in the reading.** The reading is stored once, so the n-th payment stays
  the n-th. The key travels inside the entry (`key` on each entry type): the sheet sends the
  suggestion back with the member's edits, and the server settles that key once the entry exists.
  A key is checked against the entry's kind, so it can't settle another kind's suggestion.
- **Older documents.** A subscription or event linked before keys has no key recorded. When a kind
  has links but no keys, the whole kind is settled, as it was. Bills and expenses are settled by
  any link, as before.
- **Older readings.** `recurring` and `appointment` (one each) stay in the extraction. They are
  used when the lists are empty, so documents read before this change still suggest their entry.
