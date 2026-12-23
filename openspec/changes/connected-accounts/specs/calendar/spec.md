## MODIFIED Requirements

### Requirement: External calendar accounts
A member SHALL be able to connect a CalDAV account, a Google account or a Microsoft account
through a connected account with the calendar service, or subscribe to an `.ics` link. The
account and its encrypted credentials SHALL belong to that member; only they SHALL list, sync or
disconnect it. Connecting from Calendar SHALL create or renew the connected account, and
disconnecting from Calendar SHALL turn its calendar service off.

#### Scenario: Wrong password
- **WHEN** a member connects a CalDAV account with a password the server refuses
- **THEN** Homy answers a validation error and stores nothing

#### Scenario: Pick calendars
- **WHEN** a member has connected an account
- **THEN** they see its calendars, which ones are already in Homy, and add any of them as Mine,
  or as Family if they are the owner or an admin

#### Scenario: Someone else's account
- **WHEN** a member asks for, syncs or deletes another member's account
- **THEN** Homy answers 404

#### Scenario: Provider not set up
- **WHEN** the server has no OAuth app for Google or Microsoft
- **THEN** that source shows "Not set up on this server" and sign-in can't start

#### Scenario: Private networks off
- **WHEN** the installation doesn't allow private networks and a member connects a CalDAV
  server or an `.ics` link on one
- **THEN** Homy refuses it, and an existing account on one stops syncing with that error

#### Scenario: Installation sign-in clients
- **WHEN** the server has no Google or Microsoft variables but an admin registered that
  provider in Connected services
- **THEN** calendars sign in with that client, and its Microsoft tenant

#### Scenario: Sign in with Google or Microsoft
- **WHEN** a member finishes signing in on the provider's page
- **THEN** the account is stored and the member returns to the calendar picker; the sign-in
  state works once and expires after 15 minutes
