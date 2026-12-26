## Decisions
- **One look per space, not per member.** People talk about "the green one"; a color each member
  picks for themselves would break that. So who may change it follows who manages the space.
- **The badge is the only place a space's color shows.** Calendars and address books have colors
  too: an event keeps its calendar's color and the space's badge sits beside it. A colored panel or
  row would also fight the ember and the module washes (DESIGN.md).
- **Never color alone.** The badge always has the icon, and its accessible name says the space and
  who sees it. Eight colors run out; icons and names still tell spaces apart.
- **Defaults come from a trigger.** Spaces are made in five places, two of them SQL triggers. One
  `BEFORE INSERT` trigger gives each the color the fewest spaces of the household have.
- **A mark in a button is a picture.** Tiles and rows are buttons already, and a button inside a
  button breaks keyboards and screen readers. There the card opens from the item's menu.
- **Names, not hex, on the wire**, as for calendars: each theme draws them with its own lightness.
- **An archive's look is a wish.** An import drops a color or icon the server doesn't know.
