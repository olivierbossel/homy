## MODIFIED Requirements

### Requirement: Colors of calendars
Events SHALL show the color of their calendar, and the icon of its space when several spaces are selected and it is not the member's own. The panel of calendars SHALL list them under the name
of the space each is in, Mine first, then Family, then the others. Family's default
calendar SHALL be made blue, a member's own violet, and a shared space's in the color the fewest calendars of the household have, and the form for a new one SHALL start on the color the
fewest of the calendars the member sees have.

#### Scenario: Grouped by space
- **WHEN** a member with Mine and Family selected opens Calendar
- **THEN** the panel lists their own calendars under "Mine" and the household's under "Family"

#### Scenario: Default color
- **WHEN** a household is created
- **THEN** its Family calendar and the owner's own are blue and violet

#### Scenario: A new one
- **WHEN** a member whose calendars are violet and blue adds one
- **THEN** the form starts on a color neither has

#### Scenario: Which calendar
- **WHEN** a member opens a day with an event
- **THEN** the event's row has its calendar's color and name

#### Scenario: Bills and renewals
- **WHEN** a member with Mine and Family selected looks at a day with a Family bill and a subscription of their own
- **THEN** the bill has Family's icon and the subscription has none
