## Listening on the server
- Whisper small as int8 ONNX, on the ONNX Runtime Homy already ships: an encoder and one merged
  decoder. The original model is Apache-2.0. It finds the language by itself, among about 99.
  A word or two ("Oui.") sounds like many languages: when it is less than 75% sure, it uses the member's
  language, from the app or the linked chat.
- The runner is ours: log-mel spectrogram, greedy decoding, and no timestamps. A recording over
  30 seconds is cut at its quietest moment near the end of each window.
- Whisper invents sentences for silence. Silent recordings never reach it, and a guess it is unsure
  of while it says nobody speaks is dropped. A phrase repeated over and over is cut.
- Loaded, it takes a few hundred MB: it is unloaded after five minutes without a recording.

## Recordings
- Chat apps send Ogg Opus. It is decoded in Rust (`opus-decoder` has no unsafe code), because
  recordings come from outside and ffmpeg is optional on a server.
- Browsers record WebM or MP4. The app turns them into 16 kHz WAV itself, so the server reads two
  formats only.
- Five minutes at most, checked while decoding.
- Recordings live in memory for the request. No table, file or log keeps them.

## What the member controls
- In the app, the text lands in the box: nothing is sent before the member presses Send.
- In a chat there is no box, so the reply quotes what Homy heard.
- "Yes" sends a prepared mail. A misheard word must not, so a spoken yes asks for a written one. A
  spoken no still cancels.
- The operator's provider is not used for voices until the household chooses it, as for photos.
- Speaking follows the member's assistant rights and monthly limit. Writing a recording down is not
  counted: the message that follows is.

## Not done
- Spoken answers, wake words, and music or audio files (WhatsApp audio that isn't a voice message
  through the bridge gets the usual "I understand…" reply).
