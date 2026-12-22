## Context
Tool results are stored as the JSON string the model received. Each app's tool returns its own shape.

## Decisions
- **Derive links at read time.** `item_links(tool, content)` parses the stored result and picks items by
  tool name. Nothing new is stored, old conversations benefit, and a cut result (over the size limit)
  just has no links. Errors never have links.
- **One table, in the assistant.** The mapping tool → (kind, field with the id, field with the label)
  lives next to the view code rather than in each app, since it describes what the app shows.
- **Deduplicate.** The calendar returns one item per occurrence; links keep the first per id.
- **`?open=<id>` on app routes.** Each page reads it once, opens the item when it is in its data (or
  fetches it), then clears the param so closing doesn't reopen it. Events also pass `date` so the
  calendar moves to that day.
- **Visibility** is the page's normal visibility: a private item of another member isn't listed and
  doesn't open.
