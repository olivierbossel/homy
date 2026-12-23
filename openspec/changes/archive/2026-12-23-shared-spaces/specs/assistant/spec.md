## ADDED Requirements

### Requirement: Assistant follows spaces
The assistant SHALL only see items in the member's visible spaces, whatever the channel (app, chat,
MCP). Tools that create items SHALL take an optional space, given as "me", "family" or a shared
space's name, and use the member's default space without it. `list_spaces` SHALL list the member's
spaces and `share_item` SHALL move an item to one of them under the same rules as the app.

#### Scenario: Asking for a hidden list
- **WHEN** the father asks the assistant what is on the gift list shared between his wife and daughter
- **THEN** the assistant does not find it

#### Scenario: Creating in a shared space
- **WHEN** the mother asks the assistant to add "scarf" to a new list in the space shared with her daughter
- **THEN** the list is created in that space
