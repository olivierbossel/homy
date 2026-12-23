## MODIFIED Requirements

### Requirement: Services of an account
A member SHALL turn the services of a connection on and off:
- Turning one off SHALL remove what it brought: the email address and its picked-up messages,
  the calendar account and its calendars, or the connection's address books and their contacts,
  with nothing changed on the provider.
- Turning one on for a password account SHALL test it first.
- Turning one on for an OAuth account whose sign-in doesn't cover it SHALL answer 409 so that the
  member signs in again.
- Disconnecting SHALL remove every service. A connection whose last service is turned off SHALL
  be removed.
- The calendar service SHALL only be offered while Calendar is on for the member, and the
  contacts service while Contacts is on.
- With the contacts service on, the member SHALL list the account's address books and add any of
  them to a space they can edit; only that member SHALL list or add them.

#### Scenario: Turn calendar off
- **WHEN** a member turns calendar off on a Google connection that has a calendar added
- **THEN** that calendar leaves Homy and the email address keeps working

#### Scenario: Missing scope
- **WHEN** a member turns on calendar for a Google connection signed in for mail only
- **THEN** the server answers 409 and the app offers to sign in again

#### Scenario: Turn contacts off
- **WHEN** a member turns contacts off on a connection with an address book added
- **THEN** that book and its contacts leave Homy, and the account's contacts are unchanged

#### Scenario: Someone else's account
- **WHEN** another member asks for the address books of that connection
- **THEN** the server answers 404
