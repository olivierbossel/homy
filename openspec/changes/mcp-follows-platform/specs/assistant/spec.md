## MODIFIED Requirements

### Requirement: MCP endpoint
The server SHALL expose the same tools over the Model Context Protocol at `/mcp`, authenticated
with an API token or signed in as a member, and beside them those that only agents have: the operations of the API and the
logs. Tools that delete SHALL be left out for an agent that may not delete.

#### Scenario: List and call
- **WHEN** an MCP client initialises, lists the tools and calls `search_contacts`
- **THEN** it receives the tool list and the matching contacts as text content

#### Scenario: Unauthenticated
- **WHEN** a request to `/mcp` has no valid token
- **THEN** the server answers 401
