# Pointer cursor on everything clickable

## Why
Buttons kept the browser's arrow cursor, so many clickable things (the folder list in Documents,
for example) didn't look clickable.

## What Changes
- Every enabled control a member can click shows the pointer cursor, from one global rule.
- The guideline is written in `DESIGN.md` and `CLAUDE.md`.

## Impact
- Specs: `app-shell`. Code: `apps/homy/src/index.css`. No API, data or string change.
