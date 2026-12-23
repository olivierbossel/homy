## Context
Mail (`mailboxes`, `mailboxes/oauth.rs`) and calendars (`calendar_accounts`,
`calendar/providers/{oauth,mod}.rs`) each store credentials and run their own OAuth flow.
`mail_oauth_clients` holds the admin's Google and Microsoft clients; calendars read it as a
fallback when the `HOMY_GOOGLE_*`/`HOMY_MICROSOFT_*` variables are not set.

## Decisions

### A connection holds the identity and the credentials, and services hang off it
- `connections`:
  - columns: `household_id`, `user_id`, `provider`, `account` (login or email),
    `servers JSONB`, sealed `credentials`, `services TEXT[]`, `mail_agent_access`, `status`,
    `last_error`;
  - unique on `(household_id, user_id, provider, lower(account))`.
- `mailboxes.connection_id` and `calendar_accounts.connection_id`, both `ON DELETE CASCADE`.
  - A service in `services` has exactly one linked row: the mailbox, or the calendar account.
  - Turning a service off deletes its row.
  - When the last service goes, the connection goes too.
- The service tables keep their own state: monitors, UIDs, calendars, sync errors.
  `mailboxes.secret` and `calendar_accounts.credentials` become nullable and are empty for
  connected rows.
- Zoom and `.ics` rows stay connection-less calendar accounts.

### Credentials
Sealed JSON, in one of two forms:
- `{kind: password, username, password}`;
- `{kind: oauth, grants: [{services, refresh_token, access: [{resource, token, expires_at}]}]}`.

One sign-in is one grant. Adopted rows can carry two grants (mail and calendar signed in
separately) until the member reconnects, which replaces them with one.

A token is cached per resource:
- Google has one resource (`google`).
- Microsoft has two, `outlook` (IMAP/SMTP) and `graph` (calendars, contacts). A Microsoft token
  is valid for a single resource, so the refresh token is redeemed with each resource's scopes.

A refresh runs inside `SELECT … FOR UPDATE` on the connection and checks the cache again after
taking the lock. Microsoft rotates refresh tokens, so two parallel refreshes would otherwise
lose one. A refused refresh sets the connection and its rows to `reauth`.

### Catalog in code, choices in the database
`connections::catalog` lists the providers:

| Kind | Providers |
|---|---|
| OAuth | `google`, `microsoft` |
| App-password presets | `icloud`, `fastmail`, `yahoo`, `infomaniak`, `gmx`, `zoho` |
| Login flow | `nextcloud` |
| Manual | `other` |

Each entry has its supported services, default servers and app-password help link. The member
can change preset servers under "Servers", for regional hosts such as imap.zoho.eu.

`connection_providers(provider, enabled, services)` holds the admin's choices; a missing row
means enabled with every service. `mail_oauth_clients` is renamed to `oauth_providers`.

Contacts is in the catalog but only offered once `contacts-external-sync` lands.

### One OAuth flow
- `connection_oauth_states` (15 minutes, hashed state, works once) records:
  - the `origin` (`connections`, `mail` or `calendar`);
  - the services;
  - the options: look back and monitors for mail, Teams for calendar;
  - the connection being renewed.
- `/api/connections/oauth/callback` is the new redirect URI.
- `/api/mailboxes/oauth/callback` and `/api/calendar/oauth/callback` reach the same finish, so
  clients the admin already registered keep working. The old start endpoints are wrappers.
- Scopes are only those of the chosen services, plus `openid email`. The email comes from the
  `id_token`, or else from userinfo or Graph `/me`.
- Adding a service that the grant doesn't cover answers 409 `sign in again`, and the app starts
  a sign-in for that connection.

### Adopting existing rows
At startup, `connections::adopt` turns every mailbox and calendar account without a
`connection_id` (`imap`, `google`, `microsoft`, `caldav`) into a connection, merging those with
the same member, provider kind and account. It is idempotent and runs in Rust because the
credentials are sealed with the server key.

### Nextcloud
Login Flow v2:
1. `POST {server}/index.php/login/v2` gives a login page and a poll token.
2. The app opens the page and polls `/connections/nextcloud/{state}`.
3. Homy polls Nextcloud and stores the app password it returns.

CalDAV and CardDAV are `{server}/remote.php/dav`.

## Risks
- Google apps in "Testing" lose refresh tokens after 7 days, and Gmail's scope is restricted.
  The admin panel says so.
- A Microsoft work tenant may block IMAP. The mail check then fails with the server's message
  and the account keeps its calendar.
