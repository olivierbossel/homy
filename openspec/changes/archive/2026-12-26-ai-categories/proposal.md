## Why
The AI settings are hard to read. "Assistant and reading" covers three different jobs, photos have
three settings for what one model does, "server default" says nothing about what is used, and a
provider chosen for the text in scans was ignored. A household can't tell what works by itself,
nor what an online service would improve.

## What Changes
- Eight uses in three categories: Photos (visual analysis, faces, descriptions), Documents (text in
  scans, reading bills and documents, search, sorting transactions) and Assistant.
- Each use says where it is done: without AI, on this server, or online, with one recommended model
  or service for each and what is sent when it is online.
- After a provider is added, Homy asks what to use it for. Nothing changes until that is confirmed.
- A use can take another model of the provider than its own, such as a cheaper one for sorting.
- The service chosen for the text in scans now reads them.
- "Server default" goes away as a name: the operator's provider shows as what it is, and does
  reading, search, sorting and the assistant until the household chooses otherwise.
- Photos settings gain a switch for documents and receipts.

## Impact
- Specs: `ai`, `photos`.
- Code: `homy-core/src/{ai,models,reader}.rs`, photos analysis, search and settings, accounts, bank
  statements, `packages/core/src/hooks/ai.ts`, `apps/homy/src/routes/settings-ai.tsx`.
- Migration `0151_ai_categories.sql` keeps what each household had. A provider chosen for the text in
  scans was ignored before; it goes back to "without AI", so nothing goes to a new place.
- Later changes add local models for search and language, photo quality, voice and translation.
