## ADDED Requirements

### Requirement: Tools follow enabled apps
The assistant, the MCP endpoint and chat channels SHALL only offer and run the tools of the
household's enabled apps, and the overview SHALL only cover enabled apps.

#### Scenario: MCP with Invoices off
- **WHEN** Invoices is off and an agent calls MCP `tools/list`
- **THEN** no bill tools are listed, and calling `list_bills` returns an error
