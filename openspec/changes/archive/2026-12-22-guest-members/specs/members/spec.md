## ADDED Requirements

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
- **WHEN** the owner shares it from Today
- **THEN** it is in the Family space and every member sees it
- **AND WHEN** the owner keeps another one private, it stays the child's and is no longer waiting

#### Scenario: Approval off
- **WHEN** the owner turns approval off for a child
- **THEN** the child's Family uploads go straight to Family
