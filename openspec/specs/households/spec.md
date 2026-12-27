# households Specification

## Purpose
Defines households, the shared space where a family keeps its data, and how members join and are
managed.

## Requirements

### Requirement: Current user and households
`GET /api/me` SHALL return the user, every household they belong to with their role, and the
household the request is bound to.

#### Scenario: Me
- **WHEN** an authenticated user calls `GET /api/me`
- **THEN** the response lists their households and roles

### Requirement: Household settings
Owners and admins SHALL be able to rename the household and set its default currency (ISO 4217).

#### Scenario: Member cannot rename
- **WHEN** a member tries to rename the household
- **THEN** the response is 403

### Requirement: Invitations
Owners and admins SHALL be able to create an invite with a role (admin or member) that expires
after 7 days and can be used once. An authenticated user SHALL be able to accept an invite to join
the household, and a new person SHALL be able to register with it.

#### Scenario: Join with invite
- **WHEN** a new person registers with a valid invite code
- **THEN** they become a member of that household with the invite's role and no new household is created

#### Scenario: Reused invite
- **WHEN** an invite code that was already used is redeemed
- **THEN** the request is rejected with 400

### Requirement: Member management
All members SHALL be able to list the household's members. Owners and admins SHALL be able to remove
members other than the last owner. Only owners SHALL be able to change roles.

#### Scenario: Cannot remove last owner
- **WHEN** an admin tries to remove the only owner
- **THEN** the request is rejected with 400

### Requirement: Owner chooses the household's apps
Only the household owner SHALL change which apps are on, through
`PUT /api/households/current/apps`. The household returned by `/api/me` SHALL include its enabled
apps and whether the owner has chosen them yet.

#### Scenario: Member tries to change apps
- **WHEN** an admin or member calls `PUT /api/households/current/apps`
- **THEN** the server answers 403

#### Scenario: First run
- **WHEN** a new household is created
- **THEN** every app is on, `apps_setup_done` is false, and the owner is shown a "Choose your apps"
  step; saving it sets `apps_setup_done` to true

### Requirement: Household storage defaults
A household SHALL have a default storage quota for members and a quota for its shared Family space,
both optional (no limit) and set by the owner.

#### Scenario: Owner sets the default quota
- **WHEN** the owner sets the default member quota to 5 GB
- **THEN** members without their own quota get 5 GB

### Requirement: Several households per user
A user SHALL be able to belong to several households, each with its own apps, members, data and
files. Requests SHALL act on the household named by `X-Household-Id`, or else on the one the user
used last, preferring households where their guest access has not ended.

#### Scenario: Data stays in its household
- **WHEN** a user owning two households uploads a document in one
- **THEN** listing documents in the other does not show it

#### Scenario: The last household used opens by default
- **WHEN** the user calls `POST /api/households/{id}/use` and later calls `GET /api/me` without a household header
- **THEN** `current_household_id` is that household

### Requirement: Create a household
A signed-in user allowed by the installation SHALL be able to create a household with a name and an
optional currency; they become its owner and it opens by default.

#### Scenario: Create from the app
- **WHEN** a user creates "Chalet" from the user menu
- **THEN** they are its owner, the app shows its app picker, and the household switcher lists both households

### Requirement: Join with a code
A signed-in user SHALL be able to join a household with an invite code. An invite to a household
they are already in SHALL answer 409 and stay unused.

#### Scenario: Already a member
- **WHEN** a member redeems another invite to the same household
- **THEN** the response is 409 and the invite can still be used by someone else

### Requirement: Leave a household
A member SHALL be able to leave the current household, except its last owner. Leaving, and being
removed, SHALL delete the member's private items, chat links, API tokens, conversations and pocket
money in that household, and keep Family items.

#### Scenario: Leave
- **WHEN** an admin with private and Family documents leaves
- **THEN** the Family documents stay, the private ones and their files are gone, and their API token no longer works

#### Scenario: Last owner
- **WHEN** the only owner tries to leave
- **THEN** the response is 400 and says to make someone else owner first

### Requirement: Delete a household
The owner SHALL be able to delete the current household by typing its name again. Every row and
stored file of the household SHALL be deleted; its members' other households are untouched.

#### Scenario: Delete
- **WHEN** the owner deletes "Chalet" with the name confirmed
- **THEN** its files, events and memberships are gone and the app opens the owner's other household

#### Scenario: Not the owner
- **WHEN** an admin tries to delete the household
- **THEN** the response is 403

### Requirement: No household
A signed-in user in no household SHALL still get `GET /api/me`, with `current_household_id`, `role`
and `policy` null, and SHALL be offered to create or join a household.

#### Scenario: Last household deleted
- **WHEN** a member's only household is deleted
- **THEN** the app shows "You're not in a household" with create and join actions

#### Scenario: Stale stored household
- **WHEN** the app's stored household id is one the user is no longer in
- **THEN** the app forgets it and opens the user's default household

### Requirement: Tokens and bots stay in their household
An API token SHALL answer 403 when sent with another household's `X-Household-Id`. A Telegram bot
token SHALL be connected to at most one household.

#### Scenario: Token with another household
- **WHEN** an API token is sent with the id of a household other than its own
- **THEN** the response is 403

#### Scenario: Shared bot
- **WHEN** a household connects a bot token already connected to another household
- **THEN** the response is 409
