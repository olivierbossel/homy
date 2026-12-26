## Why
The assistant, reading bills, sorting transactions and photo descriptions only ran at home for owners
who installed Ollama, pulled models by hand and added it as a provider. Everything else Homy does with
AI already runs on the server by itself. And nothing told an owner which model suits their server.

## What Changes
- "On this server" works for the assistant, reading bills and documents, sorting and photo
  descriptions, with nothing to install. Homy downloads the chosen model and llama.cpp's
  `llama-server`, runs it when needed and frees the memory five minutes after.
- Choosing one is guided: what the server has, the model recommended for it, and for each its
  download size, memory, whether it sees pictures and how it would do here. One that doesn't fit
  can't be chosen, and says how much memory it needs. After the download, Homy times it on a sample
  bill and shows the result, with a lighter model when it is slow.
- One model can be used for all four at once, so only one is ever needed in memory.
- Large downloads resume where they stopped, also after a restart, can be cancelled, and check the
  free disk space first.
- The Docker image moves to Debian 13. `HOMY_LLAMA_SERVER` gives an operator's own build.
- Ollama and compatible providers keep working as they did.

## Impact
- Server: `homy-models` (`llm.rs`, `hardware.rs`, `download.rs`, `catalog.*`), `homy-core` (`ai.rs`,
  `local_llm.rs`, `models.rs`, `reader.rs`), migration `0153_language_models.sql`, `/api/ai/settings`
  and `/api/instance/models`.
- Client: `packages/core` `hooks/ai.ts`; Settings → AI (`settings-ai-models.tsx`) and Installation →
  Models.
- Packaging: `Dockerfile`, `deploy/compose.yml`, `docs/self-hosting.md`.
