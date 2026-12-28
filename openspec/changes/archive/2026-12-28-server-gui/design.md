## Decisions
- **The server stays a program of its own.** The app runs the same `homy-server` binary that is released alone, with
  `serve --managed`: events on its stdout, commands on its stdin. No new port, and the server stops when the app dies.
- **One settings file.** The app reads and writes the same `homy.toml` as `homy-server setup`, and keeps what it doesn't
  know (`[env]`, comments).
- **Components come from the client app** through an alias (`@` is `apps/homy/src`), so both look the same without moving
  files that every other change touches. The app imports `components/ui`, `lib/utils` and the theme, nothing else.
- **Closing the window hides it.** The server is for the others in the house. Quitting stops it, and says so first.
- **Changing the data folder uses another folder.** It never moves, merges or deletes anything.

## Risks
- A computer that sleeps stops serving: the window says so in the first steps.
