## ADDED Requirements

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
