## MODIFIED Requirements

### Requirement: Personal inbox
Inbox items SHALL belong to the member who sent them. Filing an item as a document SHALL save it to
the space the member picks, else where the sender's new items go (their own space unless they chose
Family); filing it as a bill SHALL follow the same rule. An item with no known sender SHALL go to
Family.

#### Scenario: Filing to my space
- **WHEN** a member files an inbox item as a document to their own space
- **THEN** the document and its file are in their space and other adults cannot open them

#### Scenario: A bill filed by itself
- **WHEN** a member with no preference sends a bill and it is filed without a space
- **THEN** the bill and its document are in their own space
