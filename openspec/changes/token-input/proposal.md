## Why
Folder rules accept `{year}`, `{person}` and `{issuer}`, but members have to read them in the help
text and type them exactly; a typo is refused on save.

## What Changes
- Typing `{` in a folder rule lists the tokens it accepts, with what each stands for. Typing on
  filters them; Enter, Tab, a click or a tap inserts one.
- A button at the end of the field opens the same list, for phones and for discovery.
- `TokenInput` is a shared component: a field gives it its own tokens.

## Non-goals
- New tokens, or translated ones: rules are stored and checked as before.

## Impact
- Specs: `documents`. App and `packages/core` only; no server or API change.
