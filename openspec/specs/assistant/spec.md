# assistant Specification

## Purpose
TBD - created by archiving change assistant. Update Purpose after archive.

## Requirements

### Requirement: Assistant with household tools
Members SHALL be able to send messages to an assistant that answers using tools over their
household's data (overview, bills, subscriptions, budget, transactions, documents, calendar,
contacts, shopping). Tools SHALL only see and change the member's household. Each tool call and
its result SHALL be part of the stored conversation.

#### Scenario: Tool loop
- **WHEN** a member asks to add milk to the shopping list and the model calls `add_shopping_items`
- **THEN** the item is on the list, and the reply contains the tool call, its result and the final
  answer

#### Scenario: No AI configured
- **WHEN** a member sends a message and AI is not configured
- **THEN** the server answers 409 with a message explaining how to set AI up

### Requirement: Conversations
Members SHALL list, read and delete their own conversations. A conversation SHALL continue when
its id is sent with a new message.

#### Scenario: Private to the member
- **WHEN** another member of the household opens a member's conversation
- **THEN** the server answers 404

### Requirement: MCP endpoint
The server SHALL expose the same tools over the Model Context Protocol at `/mcp`, authenticated
with an API token.

#### Scenario: List and call
- **WHEN** an MCP client initialises, lists the tools and calls `search_contacts`
- **THEN** it receives the tool list and the matching contacts as text content

#### Scenario: Unauthenticated
- **WHEN** a request to `/mcp` has no valid token
- **THEN** the server answers 401

### Requirement: Tools follow enabled apps
The assistant, the MCP endpoint and chat channels SHALL only offer and run the tools of the
household's enabled apps, and the overview SHALL only cover enabled apps.

#### Scenario: MCP with Invoices off
- **WHEN** Invoices is off and an agent calls MCP `tools/list`
- **THEN** no bill tools are listed, and calling `list_bills` returns an error

### Requirement: Read-only assistant
When the assistant may not change things for a member, the assistant, MCP and chat channels SHALL
leave out the tools that create or change data, and calling one SHALL fail. A child profile SHALL add
an instruction to answer simply and keep away from money matters.

#### Scenario: MCP for a read-only member
- **WHEN** a read-only member's agent calls MCP `tools/list`
- **THEN** `add_event` and `add_shopping_items` are not listed, and calling `add_event` returns an error
