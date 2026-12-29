## MODIFIED Requirements

### Requirement: Digest content
A digest SHALL contain, for the member's apps and what they can see, today's (or the week's)
calendar, bills overdue or due soon, chores left for them and chores waiting for their OK,
their tasks that are late or due, Inbox items to review, and for weekly digests the shopping list count and for daily digests
photos from this day. A digest with nothing to say SHALL NOT be sent.

#### Scenario: Private items stay private
- **WHEN** another adult has a private event today
- **THEN** it is not in the member's digest

#### Scenario: Apps that are off
- **WHEN** Invoices is off for the member
- **THEN** their digest has no Bills section

#### Scenario: Tasks due today
- **WHEN** a task given to the member is due today, and another next month
- **THEN** their daily digest has the first one only
