## Context
Resumable uploads exist (`POST /uploads`, `PATCH /uploads/{id}` with `Upload-Offset`, 16 MB per
chunk). iOS background URLSessions take only `uploadTask(with:fromFile:)`: one request, its body a
file, retried and finished by the system.

## Decisions
- **One streamed request for the rest.** `PUT /uploads/{id}/rest` streams the body to the upload's
  file without a body limit. It refuses an offset past what was received (409), skips bytes it
  already has (a retried request starting earlier), refuses bytes past the size, and saves
  progress (fsync, then `received`) every 16 MB and when the request ends, cut or not. A cut
  transfer resumes from the saved offset, like a chunk.
- **The phone copies the rest to a temporary file.** The task's body is a copy of the file from the
  current offset, in the plugin's temp folder, removed when the task ends. The task's description
  holds the upload id and that path, so a relaunched app recognises its tasks and doesn't start
  the same upload twice.
- **The engine waits, iOS carries on.** While the app runs, the engine waits for the task. If its
  own task is cancelled (the background time ends), the transfer keeps going in iOS. Once the task
  ends, or on the next pass, the engine reads the upload's offset from the server and goes on:
  more chunks if the transfer stopped early, else the asset.
- **Relaunch.** iOS relaunches the app to report the session's events; the plugin adds
  `application(_:handleEventsForBackgroundURLSession:completionHandler:)` to the app delegate and
  calls the handler once the session's events are delivered.

## Risks
- Not tested on a real device yet; the iOS simulator and the e2e fake phone cover the protocol only.
- A copy of the rest uses as much space again on the phone while it uploads.
