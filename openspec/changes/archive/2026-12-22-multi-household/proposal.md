## Why
One Homy installation should host several households, each a separate workspace with its own apps,
members, files and chat bot. The data was already scoped per household, but nobody could create,
join, leave or delete a household from the app, a stored household id that was no longer valid
locked the app, and an invite could be used up by someone already in the household.

## What Changes
- Create a household from the switcher (name, currency); the creator is its owner and picks its apps.
- Join another household with an invite code from the switcher; an invite to a household you are
  already in answers 409 and stays unused.
- The household used last opens by default (`POST /households/{id}/use`, `last_used_at`).
- Leave a household (`POST /households/current/leave`): the member's private items, chat links,
  tokens, conversations and pocket money there are deleted; the last owner can't leave.
- Removing a member deletes the same things.
- The owner deletes a household (`DELETE /households/current`, the name typed again): every row and
  file of it goes.
- A user in no household can still sign in, see `/me` (household fields null) and create or join one.
- An API token sent with another household's `X-Household-Id` answers 403.
- One Telegram bot can't be connected to two households.

## Impact
- Migration `0023_multi_household.sql`.
- `homy-core`: `auth`, `households`, `members::detach`, `channels`, new `instance` (stub for change 2).
- `homy-api`: `SignedIn` extractor, household routes; `/me` fields become optional.
- App: switcher, Settings → Household danger zone, no-household screen, access-ended fallback.
