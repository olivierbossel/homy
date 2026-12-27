## MODIFIED Requirements

### Requirement: Installation settings
Admins SHALL choose who can create an account (anyone, or only with an invite code) and who can
create a household (anyone signed in, or only admins). Until set, signup SHALL follow
`HOMY_ALLOW_SIGNUP`. `GET /api/health` SHALL say whether signup is open and whether no account
exists yet.

#### Scenario: Invite only
- **WHEN** signup is invite only and someone registers without a code
- **THEN** the response is 403, and the register screen asks for an invite code instead of a household name

#### Scenario: Only admins create households
- **WHEN** household creation is limited to admins and a member calls `POST /api/households`
- **THEN** the response is 403 and the user menu offers only "Join with a code…"
