## Decisions
- The album is made from the same search the view runs (the event's time range, or the place's
  city), up to the 300 photos the view shows, in the space new photos go to.
- Places has no e2e test: places need GPS photos and the GeoNames data. They share the code path
  of events.
