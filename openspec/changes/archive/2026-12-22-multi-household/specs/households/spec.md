## ADDED Requirements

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
- **WHEN** a user creates "Chalet" from the household switcher
- **THEN** they are its owner, the app shows its app picker, and the switcher lists both households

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
