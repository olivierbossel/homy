## ADDED Requirements

### Requirement: Colors of calendars
Events SHALL show the color of their calendar and no other. The panel of calendars SHALL list them under the name
of the space each is in, Mine first, then Family, then the others, without names when one space is selected. A
space's default calendar SHALL be made in the space's color, and the form for a new one SHALL start on the color the
fewest of the calendars the member sees have.

#### Scenario: Grouped by space
- **WHEN** a member with Mine and Family selected opens Calendar
- **THEN** the panel lists their own calendars under "Mine" and the household's under "Family"

#### Scenario: Default color
- **WHEN** a household is created
- **THEN** its Family calendar and the owner's own have the colors of their spaces, which differ

#### Scenario: A new one
- **WHEN** a member whose calendars are violet and blue adds one
- **THEN** the form starts on a color neither has

#### Scenario: Which calendar
- **WHEN** a member opens a day with an event
- **THEN** the event's row has its calendar's color and name
