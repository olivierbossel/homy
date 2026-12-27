## Decisions
- **The timing follows the bar.** The bar's presence on `:root` sets both where the folders stop and how
  long they take, so the two can't drift apart.
- **`useLeaving` instead of an animation library.** It keeps the last content 200 ms, `inert`.
- **Lists, filters and pages stay instant.** Members wait for those: moving them would slow the app down.
