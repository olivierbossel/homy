## Why
An owner faces eleven models with technical names. Homy knows the server's hardware and has tested the
models on its own tasks, but neither shows where models are downloaded, and most choices in Settings →
AI are a bare list of names. People can't tell what they need, what is optional, or why.

## What Changes
- Installation → Models starts with the server's hardware and free disk, and the one language model
  worth downloading for it, with the reason; or says it is here, or that none fits.
- Models are grouped by what they are for, each group saying whether anything is left to do.
- Every model says when to choose it and how it did in Homy's tests, in words. Compare shows the numbers
  side by side, and how they were measured.
- In Settings → AI, any use with several models on this server gets the cards language models had, with
  the rating for that use first. A use Homy never scored says so.
- Settings → AI names the language model that suits the server while something it does goes without AI.
- The two face models are measured.

## Impact
- Server: `tests` in the model catalog and in the API (`LocalModel`, `LocalChoice`), `disk_free` in
  `/api/instance/models`. No migration. Catalogs without `tests` still load.
- Client: `packages/core` `hooks/ai.ts`; `components/model-guide.tsx`, Installation → Models, Settings → AI.
