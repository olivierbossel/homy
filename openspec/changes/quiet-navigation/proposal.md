# Quiet navigation, content first

## Why
The sidebar was a framed panel holding the strongest contrast on the screen (a filled switcher and
an ink pill on the current page), so the eye went to the navigation before the content.

## What Changes
- The sidebar has no background, border or shadow: it sits on the page. Its current page has a soft
  neutral fill, and every row shares one shape. The phone's dock marks its page the same way.
- Content cards are solid with a clear edge, and the glows in the page's corners almost disappear.
- Only what floats over the content (the Ask bar, the dock) stays frosted.

## Impact
- Specs: `app-shell` (Navigation shell).
- Code: `apps/homy/src/components/shell`, `components/spaces.tsx`, `index.css`; `DESIGN.md`.
- No API, data, string or shortcut change.
