## MODIFIED Requirements

### Requirement: Connect an email address
A member SHALL connect an email address through a connected account that has the mail service:
- IMAP over TLS with a password (a preset or "Other server");
- Google or Microsoft sign-in, when the installation has that provider's OAuth client.

The connection SHALL be tested before it is saved, and the password or token SHALL be stored
sealed with the server key on the connection. Guests SHALL NOT connect addresses. Adding an
address from Settings → Email SHALL create the connection, and removing the address SHALL turn
the connection's mail service off.

#### Scenario: Wrong password
- **WHEN** a member adds an IMAP address with a password the server refuses
- **THEN** the request is rejected with 400 and the server's message, and nothing is saved

#### Scenario: Provider not configured
- **WHEN** a member starts Google sign-in and the installation has no Google client
- **THEN** the server answers 409

#### Scenario: Private network
- **WHEN** the installation doesn't allow private networks and the IMAP host resolves to 10.0.0.5
- **THEN** the address is rejected with 400
