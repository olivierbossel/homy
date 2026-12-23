## MODIFIED Requirements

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

## ADDED Requirements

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
