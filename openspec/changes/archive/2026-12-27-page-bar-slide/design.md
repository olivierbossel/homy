## Decisions
- **A transition, not an animation.** Scrolling back and forth over the edge turns the bar round from where
  it is, instead of starting again from the top.
- **Out of use before out of sight.** The bar stays mounted 200 ms to slide away. It is `inert` and hidden
  from screen readers meanwhile, and the header has its actions back at once, so each still exists once.
