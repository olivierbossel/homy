## ADDED Requirements

### Requirement: External calendar accounts
A member SHALL be able to connect a CalDAV account, a Google account, a Microsoft account, or
subscribe to an `.ics` link. The account and its encrypted credentials SHALL belong to that
member; only they SHALL list, sync or disconnect it.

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
  provider for mail sign-in
- **THEN** calendars sign in with that client, and its Microsoft tenant

#### Scenario: Sign in with Google or Microsoft
- **WHEN** a member finishes signing in on the provider's page
- **THEN** the account is stored and the member returns to the calendar picker; the sign-in
  state works once and expires after 15 minutes

### Requirement: External calendar sync
External events SHALL be stored as Homy events and synced both ways: local changes are sent
first, then the service's changes are read, and the service wins a conflict. Sync SHALL run
every 15 minutes, when the member opens their calendars, and on request.

#### Scenario: Edit in Homy
- **WHEN** a member creates, changes or deletes an event of a writable external calendar, in the
  app, from a device or through the assistant
- **THEN** the change reaches the service on the next sync

#### Scenario: Edit on the service
- **WHEN** an event changes or is deleted on the service
- **THEN** Homy shows the change after the next sync

#### Scenario: Sync error
- **WHEN** a sync fails
- **THEN** the calendar keeps its events and its settings show the error; when the service asks
  to sign in again, the settings offer it

#### Scenario: Disconnect
- **WHEN** a member disconnects an account
- **THEN** its calendars and their events leave Homy, and nothing changes on the service

### Requirement: Read-only calendars
`.ics` subscriptions and calendars the service doesn't let the member write SHALL be read only:
the API, CalDAV and the assistant refuse to change their events, and the app shows their events
without edit actions and leaves them out of the calendar choice for new events.

#### Scenario: Change a subscription's event
- **WHEN** someone tries to change an event of an `.ics` subscription
- **THEN** Homy refuses, and the app shows the event as read only
