## Decisions
- **Each app answers for itself.** The palette calls the apps' existing searches at the same time instead of a new global
  route, so rights, spaces and hidden calendars stay each app's own. One slow or failing app holds back no other.
- **Loaded lists are searched on the device:** albums, people, subscriptions, shopping items, chores.
- **Order is fixed** by app. Late answers never take the place of a row the member chose.
- **A look-alike is never what Enter opens** while something may still hold the words: documents and photos found by their
  content or a likeness are listed, but highlighted only when nothing else is found.
- **Events are matched in Rust** with `fold`, like file names, and given once: at the next occurrence, else the last.
- **`fold_sql`** does the same in SQL for the other apps. `unaccent` would need an extension the embedded database may lack.
- **Recents stay on the device**, by member and household, and go at sign-out: they hold names, which logs and the
  server never get. They follow the selected spaces and the apps that are on; one that was deleted is dropped when picked.

## Risks
- Several requests per pause in typing. They wait 150 ms, start at 2 letters (3 for photos) and are cancelled when typing goes on.
