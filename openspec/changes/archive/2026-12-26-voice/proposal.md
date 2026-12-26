## Why
Asking Homy something means typing it, and voice messages sent to it in Telegram or WhatsApp are
ignored. People with full hands, small children or little patience for keyboards speak instead.

## What Changes
- "Voice" becomes an AI setting: without AI (members write), a model on this server (the default,
  Whisper small, about 250 MB) or an online service that listens (OpenAI recommended).
- The assistant gets a microphone: what the member said comes back as text, to check and send.
- Voice messages from linked Telegram and WhatsApp chats go to the assistant. The answer starts
  with what Homy heard. A message waiting to be sent still needs a written yes.
- Recordings are never stored, only the words the member sends.

## Impact
- Specs: `ai`, `assistant`, `channels`.
- Code: `homy-models/src/{audio,speech}.rs`, `homy-ai/src/openai.rs`, `homy-core/src/{ai,voice}.rs`,
  the chat channels, the WhatsApp bridge, the assistant sheet, the app's microphone permissions.
- New crates: `ogg`, `opus-decoder`, `rustfft` (all Rust, nothing to install).
- No migration: 0151 already accepts the capability.
