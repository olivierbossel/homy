## Context
Every table already carries `household_id` and requests pick a household with `X-Household-Id`.
What was missing is the lifecycle around it.

## Decisions
- **Keep "household".** No rename to "workspace"; a person can simply be in several.
- **Signed in without a household.** A new `SignedIn` extractor only needs a valid session. `/me`,
  `POST /households`, `POST /invites/accept`, `GET /households` and `/households/{id}/use` use it, so
  someone whose last household is gone can still create or join one.
- **Default household.** Without a header the server opens the membership used last
  (`last_used_at DESC NULLS LAST, joined_at`), preferring those where guest access hasn't ended.
- **Detach.** Leaving and removal share `members::detach`: private items (owner_id = the member),
  chat links and link codes, calendar feeds, API tokens, conversations, pocket money and AI usage go;
  chores assigned to them become unassigned; Family items stay. Files are released after commit.
- **Delete.** `households::delete` collects the household's storage keys, deletes the household
  (every foreign key cascades) and then deletes blobs no other file row uses. Reused by the
  installation admin (change 2).
- **Client.** The session adopts the household `/me` opened when it has none, and forgets a stored
  one that answers 403 "not a member". `/me` keeps the previous data while switching, so the shell
  stays on screen. Dialogs await their mutations, since switching can unmount them.
- **Creation rights.** `instance::can_create` allows everyone for now; the installation admin
  setting comes in change 2.

## Risks
- Leaving deletes private items without a grace period. The confirmation says so.
