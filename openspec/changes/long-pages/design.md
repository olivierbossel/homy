## Decisions
- **One slim row, not the whole toolbar.** Two sticky rows take a fifth of a phone's screen.
- **A second copy, mounted only when needed.** The bar is a portal into a zero-height sticky slot of the
  shell, so nothing moves when it appears. Meanwhile the header's own actions are `inert`, unless one has
  focus, so each action exists once for the keyboard and screen readers.
- **Search types in the bar, results start at the top.** Typing brings the page to its top, where the
  page's own field takes over with the same words.
- **Files on a computer** scrolls inside its panes: the header stays in view and the bar never shows.
