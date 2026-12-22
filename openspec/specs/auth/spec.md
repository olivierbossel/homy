# auth Specification

## Purpose
Defines how people and agents authenticate to Homy: accounts, sessions, API tokens and how each
request is bound to a user and a household.

## Requirements

### Requirement: Registration
The system SHALL let a person register with an email, a name and a password of at least 10
characters. When no user exists yet, registration SHALL be open and SHALL create a household owned
by the new user. Otherwise registration SHALL require a valid invite code unless open signup is
enabled by configuration.

#### Scenario: First user
- **WHEN** the first person registers with a household name
- **THEN** an account and a household are created, the person is its owner, and a session token is returned

#### Scenario: Registration closed
- **WHEN** a person registers without an invite code after the first user exists and open signup is disabled
- **THEN** the request is rejected with 403

#### Scenario: Duplicate email
- **WHEN** a person registers with an email that already exists (case-insensitive)
- **THEN** the request is rejected with 409

### Requirement: Login and logout
The system SHALL issue a session token for a correct email and password, and SHALL reject wrong
credentials with 401 without revealing which part was wrong. Logout SHALL revoke the session.

#### Scenario: Wrong password
- **WHEN** a person logs in with a wrong password
- **THEN** the response is 401 with code `unauthorized`

#### Scenario: Logout
- **WHEN** a person logs out with a session token
- **THEN** later requests with that token are rejected with 401

### Requirement: Authenticated requests
Every endpoint except health, OpenAPI, register and login SHALL require an `Authorization: Bearer`
token. The request SHALL be bound to one household: for sessions, the one named by the
`X-Household-Id` header if the user is a member, otherwise the user's first household. For API
tokens, it SHALL be the token's household.

#### Scenario: Not a member
- **WHEN** a session request names a household the user does not belong to
- **THEN** the response is 403

### Requirement: API tokens
A user SHALL be able to create named API tokens for the current household, list them (without the
secret, with prefix and last use) and revoke them. The secret SHALL be shown only once, at
creation.

#### Scenario: Agent uses a token
- **WHEN** an agent calls the API with a valid API token
- **THEN** the request is authenticated as the token's user and household

#### Scenario: Revoked token
- **WHEN** a revoked API token is used
- **THEN** the response is 401
