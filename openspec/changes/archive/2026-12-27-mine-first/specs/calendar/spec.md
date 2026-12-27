## MODIFIED Requirements

### Requirement: Private events and per-member feeds
Events SHALL be created in the calendar or the space the member picks, else in the default calendar of
the space their new items go to (their own unless they chose Family). Each member SHALL have their own private calendar feed, containing the events of the
calendars they can see and Family events for the apps they have on.

#### Scenario: Feeds differ per member
- **WHEN** two members each have a private event and a Family event exists
- **THEN** each member's feed contains their own private event and the Family event, and not the other member's
