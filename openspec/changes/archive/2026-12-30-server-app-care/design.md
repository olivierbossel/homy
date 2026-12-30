## Decisions
- **Only a crash is tried again**, after 2, 10 and 60 seconds. A cause that the server named (port, disk, update) would come
  back each time, and an update that failed must not be tried in a loop. Ten minutes of running forgets earlier crashes.
- **The server knows backups, the app shows them.** The app runs `homy-server backups` and `check-backup`, so both work while
  the server is stopped, and the format stays in one place.
- **Backups go in `<data>/backups` at first**: it is there, writable, and left out of archives. It is on the same disk as the
  data, which the window says, with a button to choose another folder.
- **The app deletes only what its list holds**, never a path that the window sends.
- **The app's own settings are in `server-app.json`** beside `homy.toml`, which belongs to the server: it refuses names that
  it doesn't know.
- **Logs are in the system's folder for logs**, not in the data folder, which backups copy.
- **Updates are signed** with a key of their own, whatever Apple's and Windows' signatures. Installing by itself is off at
  first, since an update changes the household's database, and waits until nobody has changed anything for ten minutes.
- **A `.deb` isn't replaced**: that takes the system's password. The app says that there is a new version and opens its page.

## Risks
- The update key can't be replaced in the apps already installed: losing it ends their updates.
