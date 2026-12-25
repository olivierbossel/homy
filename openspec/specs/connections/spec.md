# connections Specification

## Purpose
Lets each member connect their outside accounts, such as Google, Microsoft or Proton Mail, once
and in one place, and choose which services and how much of their mail Homy and the assistant may
use.

## Requirements

### Requirement: Connect an account
A member SHALL connect an account by one of three ways:
- sign-in with Google or Microsoft (OAuth with PKCE);
- a provider preset with an app password, the servers filled in;
- Nextcloud's login flow;
- "Other server", with an IMAP and/or a CalDAV address.

The member SHALL choose the services the account gives Homy. Each chosen service SHALL be
tested before anything is saved. Secrets SHALL be stored sealed with the server key. Guests SHALL
NOT connect accounts.

#### Scenario: Preset with an app password
- **WHEN** a member connects Fastmail for mail and calendar with an app password
- **THEN** Homy logs in to imap.fastmail.com and finds calendars at caldav.fastmail.com
- **AND** one connection is saved, with an email address and a calendar account linked to it

#### Scenario: Wrong password
- **WHEN** the IMAP server refuses the password
- **THEN** the request is rejected with 400 and the server's message, and nothing is saved

#### Scenario: One sign-in for several services
- **WHEN** a member signs in with Google for mail and calendar
- **THEN** the sign-in asks for the Gmail and Calendar scopes once
- **AND** the address and the calendar account both use that connection

#### Scenario: Same account again
- **WHEN** a member signs in again with the same Google account
- **THEN** the existing connection is renewed instead of a second one being created

#### Scenario: Guest
- **WHEN** a guest tries to connect an account
- **THEN** the server answers 403

### Requirement: Accounts are private to their member
A member's connections SHALL be listed, changed and disconnected only by that member. Any other
member, the owner included, SHALL get 404.

#### Scenario: Owner opens a member's account
- **WHEN** the owner asks for another member's connection
- **THEN** the server answers 404

### Requirement: Services of an account
A member SHALL turn the services of a connection on and off. Turning one off SHALL remove what it
brought: the email address and its picked-up messages, the calendar account and its calendars, or
the connection's address books and their contacts, with nothing changed on the provider.

#### Scenario: Turn calendar off
- **WHEN** a member turns calendar off on a Google connection that has a calendar added
- **THEN** that calendar leaves Homy and the email address keeps working

#### Scenario: Turn contacts off
- **WHEN** a member turns contacts off on a connection with an address book added
- **THEN** that book and its contacts leave Homy, and the account's contacts are unchanged

### Requirement: Turning a service on
Turning a service on for a password account SHALL test it first. Turning one on for an OAuth
account whose sign-in doesn't cover it SHALL answer 409 so that the member signs in again.

#### Scenario: Missing scope
- **WHEN** a member turns on calendar for a Google connection signed in for mail only
- **THEN** the server answers 409 and the app offers to sign in again

### Requirement: Disconnecting an account
Disconnecting an account SHALL remove every service. A connection whose last service is turned off
SHALL be removed.

#### Scenario: Last service turned off
- **WHEN** a member turns off the only service a connection still has
- **THEN** the connection is removed

### Requirement: Services follow the member's apps
The calendar service SHALL only be offered while Calendar is on for the member, and the contacts
service while Contacts is on. With the contacts service on, the member SHALL list the account's
address books and add any of them to a space they can edit; only that member SHALL list or add
them.

#### Scenario: Someone else's account
- **WHEN** another member asks for the address books of that connection
- **THEN** the server answers 404

### Requirement: Assistant access to mail
Each connection with mail SHALL record what the assistant may do with that mail: `none`, `read`,
`draft` or `send`. The member chooses it when connecting, may change it later, and it defaults
to `none`. The access SHALL decide which mail tools the member's assistant gets for that account:
`read` allows searching and reading, `draft` also saving drafts, `send` also preparing messages
to send. Other members' accounts are never reachable.

#### Scenario: Chosen at connect
- **WHEN** a member connects with assistant access `read`
- **THEN** the connection shows `read` and only its member can change it

#### Scenario: No access, no tools
- **WHEN** every mail account of a member has access `none`
- **THEN** their assistant has no mail tools

#### Scenario: Read can't draft
- **WHEN** an account has access `read` and the assistant asks to save a draft in it
- **THEN** the tool fails and nothing is saved

### Requirement: Tokens and sign-in again
Homy SHALL refresh access tokens when they expire, one refresh at a time per connection, and
SHALL keep a rotated refresh token. When the provider refuses the refresh, the connection and
its services SHALL show `reauth`. Signing in again SHALL clear that status.

#### Scenario: Refused refresh
- **WHEN** the provider answers `invalid_grant` to a refresh
- **THEN** the connection's status is `reauth` and calendars stop syncing until the member
  signs in again

### Requirement: Providers the installation offers
Installation admins SHALL turn each provider of the catalog on or off, and choose which of its
services members may use. Members SHALL see only the providers that are on. Google and Microsoft
SHALL be offered only once their OAuth client is set. A provider that is off SHALL be refused
with 409.

#### Scenario: Turn iCloud off
- **WHEN** an admin turns iCloud off
- **THEN** members don't see it, and connecting it answers 409
- **AND** existing iCloud connections keep working

### Requirement: Existing accounts become connections
Email addresses and calendar accounts that were connected before connections existed SHALL become
connections when the server starts. The ones of one member, with the same kind and login, SHALL
be merged into one connection. Their monitors, calendars and sync state SHALL be kept.

#### Scenario: Gmail address and Google calendar
- **WHEN** a member had ann@gmail.com in Email and the same Google account in Calendar
- **THEN** after the upgrade they have one Google connection with mail and calendar

### Requirement: Messages waiting for confirmation
A message the assistant prepares to send SHALL wait for its member: it is listed in the app with
its account, recipients, subject and text, and leaves only when the member sends it. The member
MAY cancel it. A message not sent within an hour SHALL expire. Only its member sees or acts on it.

#### Scenario: Confirm in the app
- **WHEN** the member sends a waiting message
- **THEN** it is delivered through the account's SMTP server and marked sent

#### Scenario: Expired
- **WHEN** the member tries to send a message prepared more than an hour ago
- **THEN** the server answers 409 and nothing is delivered

#### Scenario: Someone else's message
- **WHEN** another member asks to send or cancel it
- **THEN** the server answers 404

### Requirement: Proton Mail through Proton Mail Bridge
Homy SHALL offer a Proton Mail preset for mail. Its servers SHALL be Proton Mail Bridge's on the
machine Homy runs on (IMAP 127.0.0.1:1143, SMTP 127.0.0.1:1025), and the member MAY change them.
The connect form SHALL ask for the Bridge password and link to Proton's Bridge setup page.

A plain connection to a mail server on this machine SHALL use STARTTLS when the server offers
it, accepting the server's own certificate. When the server refuses STARTTLS, the connection
SHALL stay plain.

#### Scenario: Connect Proton Mail
- **WHEN** a member picks Proton Mail, enters their address and Bridge password, and Bridge
  listens on another port that the member enters
- **THEN** Homy logs in to Bridge on 127.0.0.1 and saves a mail connection

#### Scenario: Bridge offers STARTTLS
- **WHEN** the local server answers STARTTLS with a self-signed certificate
- **THEN** Homy logs in over TLS

#### Scenario: Local server without STARTTLS
- **WHEN** the local server refuses STARTTLS
- **THEN** Homy logs in over the plain connection

### Requirement: One place for accounts
Settings → Connected accounts SHALL be the only place a member connects, renews, checks and
disconnects an account that gives Homy mail or calendars. Apps SHALL link there instead of
offering their own forms. The mail of an account SHALL show in its row, as the mailboxes spec
describes under "What was picked up".

#### Scenario: Mail of an account
- **WHEN** a member has an account with mail
- **THEN** its row shows the address and what it picks up, and "Picked up" lists its messages

#### Scenario: From Calendar
- **WHEN** a member wants calendars of an account they haven't connected
- **THEN** Calendar sends them to Settings → Connected accounts
