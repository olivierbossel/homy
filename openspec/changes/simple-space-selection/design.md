## The selection
- `space_views.selected` is one list per member and household. No row means Mine and Family, so a new member
  needs none.
- Spaces the member no longer sees are dropped when it is read. If nothing is left, it is Mine and Family:
  an app is never empty because of a space that is gone.
- It is a filter, not a permission. An item outside the selection still opens by its link, and an app asked
  for one space by name answers for that space.
- Being added to a space does not select it: someone else should not change what a member's apps show.

## Totals
- The month of a budget is still worked out per space, then added up. Rollover and one-month amounts belong
  to the budget of one space, so adding transactions first would give wrong numbers.
- Each line keeps its parts, so the app can say what each space planned and spent, and edit one of them.
- A change to a budget always names its space. The dialog asks "Budget of" when several selected spaces can
  be edited.
- Suggestions carry their space: an amount goes to the budget of the space where the money was spent.

## The dot
- A plain dot after the title, with the space's name on hover and keyboard focus. With one space selected
  there is no dot, since it would say the same on every row.
- Color alone is not enough: the name is always in the accessible name, and the dot opens the card with
  the space and who sees it.
- Pickers and settings keep the badge with the icon, where the member chooses a space.

## Not done
- Per-app selections: they would bring back the question "what am I looking at".
- Converting old choices: `hidden` and `focus` meant something else, so everyone starts from the default.
