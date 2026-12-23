## REMOVED Requirements

### Requirement: Email sign-in providers
**Reason**: Replaced by "Connected services", which covers every provider and service rather
than email only.
**Migration**: Existing Google and Microsoft clients move to `oauth_providers`. The
`/instance/mail-sign-in` endpoints still work.

## ADDED Requirements

### Requirement: Connected services
Installation admins SHALL:
- set an OAuth client (id, secret, and a tenant for Microsoft) for Google and Microsoft;
- see the redirect URI to register;
- remove a client;
- turn each catalog provider and each of its services on or off.

The secret SHALL never be returned. Non-admins SHALL get 403.

#### Scenario: Configure Google
- **WHEN** an admin saves a Google client id and secret
- **THEN** members see Google when connecting an account
- **AND** reading the settings returns the client id but not the secret

#### Scenario: Not an admin
- **WHEN** a member who isn't an installation admin saves a client
- **THEN** the server answers 403
