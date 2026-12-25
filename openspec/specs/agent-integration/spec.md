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
