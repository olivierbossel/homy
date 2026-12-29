# members Specification

## Purpose
Defines what each member of a household may use: child and guest profiles, apps, AI limits,
storage quotas and approvals.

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

### Requirement: Guest members
The owner SHALL be able to make a member a guest, by invite or in the member's controls. A guest SHALL
only have the Calendar and Shopping apps, whatever the household's or member's app settings, SHALL have
no Inbox, no storage and AI off, and SHALL keep the member role.

#### Scenario: Guest invite
- **WHEN** the owner invites someone as a guest with a last day and they sign up with the code
- **THEN** their profile is guest with that last day, and their apps are Calendar and Shopping

#### Scenario: Apps cannot widen a guest
- **WHEN** the owner turns every app back on for a guest
- **THEN** the guest still gets 404 from the Invoices API and 403 from the Inbox

#### Scenario: Only owners invite guests
- **WHEN** an admin asks for a guest invite, or the owner asks for a guest invite with the admin role
- **THEN** the request is refused

### Requirement: Guest access ends
A guest with a last day SHALL lose access to the household the day after it, on every request, until the
owner moves or clears the date, and the app SHALL tell them their access has ended.

#### Scenario: Last day passed
- **WHEN** the owner sets a guest's last day to yesterday
- **THEN** the guest's requests answer 403 "guest access ended", and the app shows that their access
  ended with a sign-out button

#### Scenario: Extended
- **WHEN** the owner clears the last day
- **THEN** the guest's requests succeed again

### Requirement: Upload approval for children
A child's policy SHALL include whether their uploads to Family need approval, on by default. When on, a
document or photo they put in Family SHALL stay in their own space, marked as waiting, until the owner or
an admin shares it with the Family or keeps it private.

#### Scenario: Waiting upload
- **WHEN** a child with approval on uploads a document to Family
- **THEN** it belongs to the child, is marked waiting, and other adults do not see it

#### Scenario: Guardian decides
- **WHEN** the owner shares it from their Inbox
- **THEN** it is in the Family space and every member sees it
- **AND WHEN** the owner keeps another one private, it stays the child's and is no longer waiting

#### Scenario: Approval off
- **WHEN** the owner turns approval off for a child
- **THEN** the child's Family uploads go straight to Family
