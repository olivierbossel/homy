# agent-integration Specification

## Purpose
Lets agents outside Homy, such as OpenClaw, work with a household through a member's API token.

## Requirements

### Requirement: OpenClaw skill
The repository SHALL ship an OpenClaw skill that lets an agent use Homy with a member's API token:
calling the assistant tools and uploading files to the inbox.

#### Scenario: Ask through the skill
- **WHEN** the agent runs `homy.sh call search_contacts '{"query":"martin"}'` with a valid token
- **THEN** it prints the matching contacts from the member's household

#### Scenario: File a photo
- **WHEN** the agent runs `homy.sh upload facture.jpg "from Telegram"`
- **THEN** an inbox item with source `agent` is created and its id is printed, and
  `homy.sh status <id>` shows its processing status

#### Scenario: Bad token
- **WHEN** the token is missing or revoked
- **THEN** the script exits non-zero with a message saying how to create a token

### Requirement: Agents sign in as a member
The MCP endpoint SHALL let an agent sign in with OAuth 2.1: discovery, registration, authorization code
with PKCE, and refresh tokens that work once. The member SHALL see where access goes and choose the
household and what the agent may do. An agent SHALL never have more rights than the member has now, and
its tokens SHALL work on the MCP endpoint only.

#### Scenario: Connect Claude
- **WHEN** a member adds Homy's MCP address in Claude and allows it to look things up
- **THEN** Claude lists the tools that read, and none that change something

#### Scenario: Not signed in
- **WHEN** an agent calls the endpoint without a token
- **THEN** the response is 401 and says where to sign in

#### Scenario: Refused
- **WHEN** the member doesn't allow the agent
- **THEN** they go back to the agent, which gets no access

#### Scenario: A stolen token
- **WHEN** a refresh token is used again more than a minute after it was renewed
- **THEN** the agent is disconnected

### Requirement: Connected agents
Members SHALL see the agents connected as them, what each may do and when it was last used, and SHALL
disconnect them. Leaving the household SHALL disconnect them too.

#### Scenario: Disconnect
- **WHEN** a member disconnects an agent
- **THEN** its next call is refused with 401
