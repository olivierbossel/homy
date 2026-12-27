## Decisions
- **Sizes first.** The number of photos in each section is enough to place every row, so the scrollbar is
  right from the start and a jump lands at the right height before any photo is loaded.
- **Pages by position.** `GET /api/photos` already takes `limit` and `offset`. Pages of 100 load once
  scrolling settles, only for what is on screen, and those left behind are dropped from memory.
- **The device's time zone cuts the days**, as it does for the dates shown on photos. An unknown zone falls
  back to UTC.
- **No new dependency.** Square cells and fixed titles make the layout a small pure function, tested alone.
- **Search results stay a list** of at most 300, by relevance.
