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

### Requirement: Agents follow the platform
Agents on the MCP endpoint SHALL be able to search the operations of Homy's API and run those they find, as the member they
act for and with the checks the app gets. A new operation of an open area SHALL be reachable without other work. Operations
of apps that are off SHALL not exist.

#### Scenario: No tool for it
- **WHEN** a member asks their agent for a new photo album, and no tool makes one
- **THEN** the agent finds `create_album`, reads its arguments and runs it, and the album is in Photos

#### Scenario: Someone else's album
- **WHEN** an agent runs an operation on an item its member can't see
- **THEN** it is refused, as in the app

#### Scenario: A new area
- **WHEN** a feature adds an area to the API and nobody decided whether agents may use it
- **THEN** agents don't get it, and the server's tests fail until it is decided

### Requirement: What stays with the member
Agents SHALL NOT run operations that make links for people without an account, passwords or tokens, that change members or
their rights, connected accounts or the installation, or that send mail. Calendars, address books and mail SHALL only be
reached through their tools, which follow the setting for agents of each.

#### Scenario: A public link
- **WHEN** an agent with every permission tries to share a file by link
- **THEN** there is no such operation for it

### Requirement: Deleting is a permission of its own
The member SHALL choose whether an agent may delete, apart from adding and changing, off by default. Without it, no tool
that deletes SHALL be listed or run. Agents connected before this choice existed SHALL NOT delete.

#### Scenario: May change, not delete
- **WHEN** a member allows an agent to add and change things only
- **THEN** it gets `add_event` and `operation_change`, and neither `delete_event` nor `operation_delete`

### Requirement: Protocol versions
The MCP endpoint SHALL serve version 2026-07-28, where each request stands alone, and the earlier versions that start with
`initialize`. Tools SHALL say whether they only read and whether they delete. Requests from the web pages of other sites
SHALL be refused.

#### Scenario: An older agent
- **WHEN** an agent starts with `initialize` and asks for 2025-06-18
- **THEN** it is served in that version

#### Scenario: An unknown version
- **WHEN** a request names a version Homy doesn't know
- **THEN** the answer is 400 and lists the versions it knows
