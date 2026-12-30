## ADDED Requirements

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
