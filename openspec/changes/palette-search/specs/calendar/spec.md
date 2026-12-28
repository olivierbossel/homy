## ADDED Requirements

### Requirement: Event search
`GET /api/events/search` SHALL find events whose title and place hold every word asked, whatever case and accents, among
those the calendar shows the member: their selected spaces without the calendars they hid, and what they are invited to
and didn't decline. Each event SHALL come once, at its next occurrence or else its last, the coming ones first.

#### Scenario: A repeating event
- **WHEN** a member searches "yoga" and a weekly "Yoga" began last year
- **THEN** it is found once, at its next occurrence

#### Scenario: Another member's event
- **WHEN** a member searches for the title of a private event of another member
- **THEN** nothing is found
