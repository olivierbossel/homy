## Decisions
- **An icon, not a color, a name tag or faces.** Color is taken; names don't fit in a month cell; Family's faces are
  the whole household, and two spaces with the same people would look the same. The sidebar is the legend, and the
  item's menu names the space on touch screens.
- **Marked even when it is the only selected space.** One rule without an exception: not mine means marked.
- **Group and Lock are no longer given or offered.** Group looks like Family's People at 14px, and every shared space had
  it. The API still accepts both for older apps. The migration can't tell a chosen Group from the default: it changes too.
- **Default calendars no longer follow their space**, which has no color: Family blue, a member's own violet, a
  shared space's the least used. Existing ones keep theirs.
