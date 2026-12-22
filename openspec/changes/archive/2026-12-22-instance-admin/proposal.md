## Why
With several households on one installation, someone has to run the installation itself: decide
who can sign up and create households, see what the server holds, and clean up a household nobody
uses. Signup was only an environment variable and there was no admin role.

## What Changes
- `users.is_admin`: the first account (and, on upgrade, the earliest one) administers the
  installation; `HOMY_ADMIN_EMAILS` makes listed accounts admins when they register or sign in.
- Installation settings: who can create an account (open, or invite only) and who can create a
  household (anyone signed in, or admins only). Signup follows `HOMY_ALLOW_SIGNUP` until set.
- Admin area (`/admin`, "Installation" in the user menu): households with owner, members, storage,
  apps and creation date; users with their number of households and an admin switch; the settings;
  delete a household with type-to-confirm. Admins never see household content.
- `/health` says whether signup is open and whether no account exists yet; the register screen asks
  for a code and hides "Household name" on an invite-only server.
- `/me` gains `is_admin`. Signing out works without a household.

## Impact
- Migration `0024_instance.sql`; `homy-core::instance`; `AdminAuth` extractor; `routes/instance.rs`.
- App: `routes/admin.tsx`, user menu, register screen, no-household screen link.
- Docs: `docs/self-hosting.md` (`HOMY_ADMIN_EMAILS`).
