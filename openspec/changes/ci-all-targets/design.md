## Decisions
- **One workflow per kind of target** (`server-binary.yml`, `server-app.yml`, `desktop-app.yml`, `ios-app.yml`,
  `android-app.yml`), called by `apps.yml` and `release.yml`: a release can't build differently from a change.
- **The apps get the server of the same run.** It is built once per system and handed on as an artifact.
- **One flow for every app** (`e2e/apps/homy.mjs`): desktop, iPhone, iPad, Android phone and tablet. A cargo feature (`e2e`)
  that nothing shipped has lets it run scripts in the app's page, with Tauri's own `eval_with_callback`. WebdriverIO's embedded
  driver does the same but its published crate has no phone parts, and Maestro would be a second set of tests.
- **The shipped package** is also installed from each installer and opened, since the tested build isn't quite the same.
- **Optional secrets.** A step that needs one is skipped with a warning when it is missing, never on a pull request.

## Risks
- macOS runners queue: outdated runs are cancelled, and only changes to what ships start `apps.yml`.
