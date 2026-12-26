## Why
Households get letters, contracts and manuals in languages not everyone at home reads. Today a member
copies the text into another service, which sends a private document to a company they never chose.

## What Changes
- "Translation" becomes an AI setting: a language model on this server, an online service (Claude
  recommended), or off. There is no way without AI.
- A document gets a Translate button and menu item. Homy translates its text to the language the member
  uses the app in, or another one they pick, and keeps it beside the original.
- Long documents are translated in parts in the background, with progress.
- The assistant can translate a document too.

## Impact
- Specs: `ai`, `documents`, `assistant`.
- Code: `homy-core/src/ai.rs`, `homy-core/src/apps/documents/{translations,tools}.rs`, the document
  routes and worker, the document sheet, AI settings.
- Migration 0154: table `document_translations`.
