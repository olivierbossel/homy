## ADDED Requirements

### Requirement: Links to what the assistant found
Tool results in a conversation SHALL carry links to the bills, events, documents, photos, contacts and
shopping lists they found or changed, at most six per result and each item once, and the app SHALL show
them as chips that open the item in its app.

#### Scenario: Chip opens the list the assistant changed
- **WHEN** the assistant adds items to the shopping list with a tool
- **THEN** the tool result has a link of kind `list` with that list's id
- **AND** the chip opens the Shopping app on that list

#### Scenario: Calendar occurrences link once
- **WHEN** the calendar tool returns three occurrences of the same weekly event and a bill due date
- **THEN** the result links the event once, with the first occurrence's date, and the bill once

#### Scenario: Errors have no links
- **WHEN** a tool fails or its result was cut
- **THEN** its result has no links
