## MODIFIED Requirements
### Requirement: Agent access per calendar
Each calendar SHALL have an agent access level: none, read or write (write by default for a new
calendar). The assistant, the MCP endpoint and chat channels SHALL only read events of calendars
with read or write access, and SHALL only create, change or delete events in calendars with write
access.

#### Scenario: New calendar
- **WHEN** a member creates a calendar without choosing its agent access
- **THEN** agents can read, add and change its events

#### Scenario: Calendar closed to agents
- **WHEN** a calendar has agent access none and an agent lists the calendar range over MCP
- **THEN** its events are not in the result

#### Scenario: Read-only calendar
- **WHEN** an agent calls `add_event` for a calendar with read access
- **THEN** the call fails and no event is created
