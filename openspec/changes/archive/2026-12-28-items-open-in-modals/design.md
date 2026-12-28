## Decisions
- **Centred on the content, in CSS alone.** The shell is centred and the sidebar has a fixed width, so the
  middle of the content is always half the sidebar and its gap from the middle of the window
  (`--content-shift`). No measuring, right at any size, and zero where there is no sidebar.
- **One component for every modal**, confirmations included, so that a phone has one behaviour.
- **Large modals hang from a fixed top.** Centred vertically, they would jump as their content loads.
- **My settings stay a drawer**: the app has to be in view to show what each setting changes.
- **In Month, a double-click on an item opens it**; only the rest of the day adds an event.
