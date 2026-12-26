## Decisions
- **The server doesn't change.** The dev API is in the fakes process. It opens a member's session by
  adding a row to `sessions` in the dev database, so no sign-in without a password exists in Homy.
- **Real paths.** A Telegram message is an update the server polls; a WhatsApp message is a signed
  call to the bridge route. Linking a chat uses a real link code.
- **Who may call it.** Only a loopback `Host` and the app's `Origin` (or none, for scripts), so a
  web page open in the same browser can't take a session.
- **A simulated tab** keeps everything it stores in `sessionStorage`, under the member's id:
  the owner's session, language and theme stay as they are, and a reload keeps the member.
- **Nothing ships.** `apps/homy/src/dev` is only reachable behind `import.meta.env.DEV`; the app's
  build fails if its marker is in the output. Its strings are English only and its hooks stay out
  of `packages/core` for that reason.
