## Decisions
- **Text logic in core** (`tokens.ts`: `tokenAt`, `filterTokens`, `insertToken`), without DOM, so it
  is unit tested and a React Native field can reuse it.
- **Focus stays in the field.** Rules save on blur, so the list is a popover anchored to the field
  (combobox with `aria-activedescendant`) instead of a menu that takes the focus. cmdk's own list
  expects its own search input, so the options are plain `role="option"` rows.
- **The button writes nothing until a token is picked**, so closing the list leaves no stray `{`.
- **Only a closed token is replaced past the caret** (`{ye|ar}`); text after an open `{` is kept.
