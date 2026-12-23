## ADDED Requirements

### Requirement: Email sign-in providers
Installation admins SHALL set an OAuth client (id, secret, and tenant for Microsoft) for Google and
Microsoft, see the redirect URI to register, and remove a client. The secret SHALL never be returned.

#### Scenario: Configure Google
- **WHEN** an admin saves a Google client id and secret
- **THEN** members see "Sign in with Google" when adding an email address
- **AND** reading the settings returns the client id but not the secret

#### Scenario: Not an admin
- **WHEN** a member who isn't an installation admin saves a client
- **THEN** the server answers 403
