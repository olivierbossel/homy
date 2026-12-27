## The drawer is part of the history
- The open section is kept in the history entry's state, with the section's own address shown in its
  place (TanStack Router's route masking). Back closes the drawer, on Android too, a reload keeps it, and
  a copied address opens the section's page.
- The link stays a real link to `/settings/<section>`, so it can be opened in a new tab.

## Seeing the app
- The drawer's overlay is clear: no dimming and no blur, unlike other sheets. A click beside it closes it.
- It is still modal: it can open over a Calendar dialog (Connected accounts), which stays open under it.
- On a phone it takes the full width: the panels don't fit in less.
