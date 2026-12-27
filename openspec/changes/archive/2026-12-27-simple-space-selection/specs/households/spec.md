## MODIFIED Requirements

### Requirement: Create a household
A signed-in user allowed by the installation SHALL be able to create a household with a name and an
optional currency; they become its owner and it opens by default.

#### Scenario: Create from the app
- **WHEN** a user creates "Chalet" from the user menu
- **THEN** they are its owner, the app shows its app picker, and the household switcher lists both households
