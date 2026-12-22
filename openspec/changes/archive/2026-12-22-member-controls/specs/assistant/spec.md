## ADDED Requirements

### Requirement: Read-only assistant
When the assistant may not change things for a member, the assistant, MCP and chat channels SHALL
leave out the tools that create or change data, and calling one SHALL fail. A child profile SHALL add
an instruction to answer simply and keep away from money matters.

#### Scenario: MCP for a read-only member
- **WHEN** a read-only member's agent calls MCP `tools/list`
- **THEN** `add_event` and `add_shopping_items` are not listed, and calling `add_event` returns an error
