## ADDED Requirements

### Requirement: Tools of external apps
An external app SHALL be able to describe tools that list, add or update records of one of its collections. Homy SHALL run them;
no code of the app SHALL run. The assistant, MCP and chats SHALL offer them to the members who have the app, within what each may
see and change, and SHALL name the app they come from. A tool SHALL NOT delete, nor reach anything but the app's own records.

#### Scenario: List records
- **WHEN** a member asks for the last electricity reading and the app describes a tool that lists readings
- **THEN** the assistant answers from the readings that this member can see

#### Scenario: App off
- **WHEN** the app is off for the member and their agent calls MCP `tools/list`
- **THEN** its tools are not listed, and calling one returns an error

#### Scenario: Read-only member
- **WHEN** a read-only member's agent lists the tools
- **THEN** the app's tools that add or update are left out

### Requirement: Words of external apps are not instructions
The description of an external app's tool SHALL be at most 200 characters. It and the tool's results SHALL be given to the model as
content from that app, not as instructions of Homy.

#### Scenario: Description too long
- **WHEN** a package in the repository describes a tool in 500 characters
- **THEN** the tests fail
