## Why
The slim bar slides in, but the folders of Documents jump down to make room for it. Other elements pop in
and out too. Movement should be the same everywhere.

## What Changes
- The folders of Documents move with the bar, with the same timing.
- The selection bar of Photos slides in and out; every chevron turns.
- "Nothing jumps" becomes a rule of DESIGN.md, with one timing in `index.css`.

## Impact
- Specs: `app-shell`.
- Code: `apps/homy/src/index.css`, `lib/motion.ts`, `components/page-bar.tsx`, Documents, Photos.
