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
