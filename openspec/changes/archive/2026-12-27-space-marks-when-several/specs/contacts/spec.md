## MODIFIED Requirements

### Requirement: Colors of address books
Contacts SHALL show the color of their address book, and the icon of its space when several spaces are selected and it is not the member's own. The panel of address books SHALL list them under the name
of the space each is in, Mine first, then Family, then the others. Family's default
address book SHALL be made blue, a member's own violet, and a shared space's in the color the fewest address books of the household have, and the form for a new one SHALL start on the color the
fewest of the address books the member sees have.

#### Scenario: Grouped by space
- **WHEN** a member with Mine and Family selected opens Contacts
- **THEN** the panel lists their own address books under "Mine" and the household's under "Family"

#### Scenario: Default color
- **WHEN** a household is created
- **THEN** its Family address book and the owner's own are blue and violet

#### Scenario: A new one
- **WHEN** a member whose address books are violet and blue adds one
- **THEN** the form starts on a color neither has
