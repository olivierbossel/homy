## Decisions
- Each photo is a layer with its own size, centered in the frame. The layer keeps its element (its `key` is the photo) while it leaves, so nothing is loaded or drawn again.
- CSS transitions with `@starting-style`, not keyframes: a member who goes fast, or back, interrupts a motion from where it is.
- One photo leaves at a time; those before it are dropped, so a held arrow never piles them up.
- The frame only has its transition while turning. A resized window or the details drawer moves it at once, as before.
