## Decisions
- **A small parser, not a model.** It answers at each key, offline, and is tested in both languages. What isn't clear offers
  nothing, and Ask Homy remains.
- **A day or a time makes an event; "add" or "buy" without one is shopping.** Dates are read day first. A day without a year is the
  next one to come, and a time without a day the next time it is that hour.
- **It comes first only when it is hardly a search** and no command matches: a lone date may be looked for.
- **It goes where new things go:** the member's own calendar and their first list, shown before Enter.
- **Actions close the palette and report in a toast.** Windows they open belong to `Palette`, which outlives its content.
- **No deleting:** one key too many must not lose anything.
