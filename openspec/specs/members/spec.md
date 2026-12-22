# members Specification

## Purpose
TBD - created by archiving change member-controls. Update Purpose after archive.

## Requirements

### Requirement: Member policy
Each household member SHALL have a policy: profile (adult or child), apps turned off for them,
storage quota, AI on or off with monthly message and scan limits, whether they may use chat
channels, and whether the assistant may change things for them. Only the household owner SHALL read
another member's policy or change it, and the owner's own policy SHALL NOT be restricted.

#### Scenario: Owner edits a member
- **WHEN** the owner sends `PATCH /api/households/current/members/{id}/policy` with new limits
- **THEN** the policy is saved and returned

#### Scenario: Admin cannot edit
- **WHEN** an admin sends the same request
- **THEN** the server answers 403

### Requirement: Child profile defaults
Switching a member to the child profile SHALL turn off the money apps (Invoices, Subscriptions,
Budget, Accounts) for them, make the assistant read-only, and set 200 messages and 50 scans a month
and a 2 GB quota. The owner MAY change each control afterwards.

#### Scenario: Make a member a child
- **WHEN** the owner sets a member's profile to child
- **THEN** that member's apps no longer include Invoices and the assistant cannot change data for them

### Requirement: Per-member apps
A member's apps SHALL be the household's apps minus the apps turned off for that member. The API,
navigation, assistant, MCP and channels SHALL follow the member's apps.

#### Scenario: Invoices off for a child
- **WHEN** Invoices is off for a child and the child requests `/api/invoices`
- **THEN** the server answers 404, while other members still see their bills

### Requirement: Usage and preferences
A member SHALL see their own storage and AI usage this month at `GET /api/me/usage`, and SHALL store
their preferences (language, theme, time zone, default space) with `PATCH /api/me/preferences`.
`GET /api/me` SHALL return the member's effective apps, policy and preferences.

#### Scenario: Preferences follow the member
- **WHEN** a member sets the language to French on one device
- **THEN** `GET /api/me` on another device returns `language: "fr"`

### Requirement: Storage quotas are enforced
Every upload SHALL be checked against its space's quota: the member's quota, or the household
default, for their own space; the Family quota for the Family space. Over the limit the server SHALL
answer 409 with the space, its usage and its limit, and say the household owner can raise it.
Content already stored in the space SHALL NOT be counted twice.

#### Scenario: Upload over the quota
- **WHEN** a member with a 100-byte quota holding 60 bytes uploads 60 more bytes of new content to their space
- **THEN** the server answers 409 saying their storage is full, and accepts it once the owner raises the quota

### Requirement: Storage overview
The household owner SHALL be able to read the size and quota of the Family space and of each
member's space, without any content. Members SHALL see their own space and the Family space in
their usage.

#### Scenario: A member asks for the overview
- **WHEN** a member who is not the owner requests the storage overview
- **THEN** the server answers 403
