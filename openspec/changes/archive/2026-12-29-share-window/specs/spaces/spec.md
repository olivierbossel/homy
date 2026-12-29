## ADDED Requirements

### Requirement: One Share window
The app SHALL offer one **Share…** action on everything that can be shared, which opens one window
with the ways the item can be shared: in Homy (who sees it), by link, by email, or as a contact card.
It SHALL show only the ways that the item, the member and the server allow, and no tabs when there is
only one. Guests SHALL NOT be offered links.

#### Scenario: A document
- **WHEN** a member picks Share… in the menu of a document
- **THEN** the window offers to share it in Homy and by link

#### Scenario: One way only
- **WHEN** a member shares a shopping list
- **THEN** the window shows who can see it, without tabs

#### Scenario: A guest
- **WHEN** a guest shares an item they can edit
- **THEN** the window doesn't offer a link

### Requirement: Send a link by email
A member SHALL be able to send a link they made by email, with a few words of theirs, when the server
can send emails and has a public address. Each person SHALL get an email of their own. The email
SHALL NOT contain the link's password. The system SHALL limit how many people a member writes to in
an hour.

#### Scenario: Two people
- **WHEN** a member sends a link to two addresses
- **THEN** each gets an email with the link and the member's words, without the other's address

#### Scenario: A link with a password
- **WHEN** the link has a password
- **THEN** the email says that one is needed and that the member will give it

#### Scenario: A server without mail
- **WHEN** the server can't send emails
- **THEN** the window doesn't offer email
