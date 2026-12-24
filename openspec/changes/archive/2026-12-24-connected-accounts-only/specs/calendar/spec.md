## MODIFIED Requirements

### Requirement: External calendar accounts
A member SHALL bring calendars of a CalDAV, Google or Microsoft account only through a connected
account with the calendar service, or subscribe to an `.ics` link:
- Calendar's "New calendar" SHALL offer On Homy, a subscription, or "From a connected account",
  which lists the member's accounts that have calendars and links to Settings → Connected
  accounts to connect one.
- The account and its encrypted credentials SHALL belong to that member; only they SHALL list,
  sync or remove it.
- Signing in again and disconnecting SHALL happen in Settings → Connected accounts.
- Calendar SHALL have no connect form or route of its own.

#### Scenario: Wrong password
- **WHEN** a member connects an account for calendars with a password the CalDAV server refuses
- **THEN** Homy answers a validation error and stores nothing

#### Scenario: Pick calendars
- **WHEN** a member has connected an account with calendars and picks it under "From a connected
  account"
- **THEN** they see its calendars, which ones are already in Homy, and add any of them as Mine,
  or as Family if they are the owner or an admin

#### Scenario: No account yet
- **WHEN** a member with no connected calendar account picks "From a connected account"
- **THEN** Homy says so and offers "Connect an account", which opens Settings → Connected accounts

#### Scenario: Someone else's account
- **WHEN** a member asks for, syncs or deletes another member's account
- **THEN** Homy answers 404

#### Scenario: Provider not set up
- **WHEN** the server has no OAuth app for Google or Microsoft
- **THEN** Connected accounts doesn't offer that sign-in, and Calendar has no sign-in of its own
  to start

#### Scenario: Private networks off
- **WHEN** the installation doesn't allow private networks and a member connects a CalDAV
  server or an `.ics` link on one
- **THEN** Homy refuses it, and an existing account on one stops syncing with that error

#### Scenario: Installation sign-in clients
- **WHEN** the server has no Google or Microsoft variables but an admin registered that
  provider in Connected services
- **THEN** calendars sign in with that client, and its Microsoft tenant

#### Scenario: Sign in with Google or Microsoft
- **WHEN** a member finishes signing in on the provider's page from Connected accounts with the
  calendar service
- **THEN** the account is stored and its calendars can be picked in Calendar; the sign-in state
  works once and expires after 15 minutes

#### Scenario: Sign in again
- **WHEN** an account asks to sign in again
- **THEN** its calendar's sheet says so and "Sign in again in Connected accounts" opens Settings →
  Connected accounts

#### Scenario: Old connect route
- **WHEN** a client posts a CalDAV account to `/api/calendar/accounts/caldav`
- **THEN** the server refuses it and nothing is saved
