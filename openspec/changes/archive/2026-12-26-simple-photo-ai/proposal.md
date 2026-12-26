## Why
Photo search, descriptions and document detection were off until an admin downloaded a large model
or added a provider, though part of each works without AI. The page only offered "Off" and didn't
say why.

## What Changes
- A new source, `simple`: no AI, only rules and what is already known. It is the default for photo
  search, photo descriptions and documents among photos. Off stays a choice.
- Simple descriptions say where, when and who. Simple document detection looks for a printed page
  and only suggests: members send a photo to the Inbox or keep it.
- The choices in Household settings → AI are grouped (without AI, local models, online services),
  and link to what is missing.
- Things and animals, and faces, need a model: they have no simple option and stay off by default.

## Impact
- Specs: `ai`, `photos`.
- Code: `homy-models/src/paper.rs`, `homy-core/src/ai.rs`, `homy-core/src/apps/photos/documents.rs`,
  `apps/homy/src/routes/settings-ai.tsx`, `apps/homy/src/apps/photos/`.
- Migration `0140_simple_photo_ai.sql`; it queues a look at the photos already there.
