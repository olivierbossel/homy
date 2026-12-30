## ADDED Requirements

### Requirement: Act on several shared things at once
The Shared page SHALL let the member pick several rows of a tab, or all of them including those not loaded yet, and act on
them together: copy, stop or delete links for good, and change who sees items or make them the member's alone.
Managers SHALL be able to approve or refuse the picked links of children. An action SHALL be offered only when a picked row
allows it, and SHALL only apply to those that do. Stopping and deleting links SHALL ask first, with their number.
When some can't be changed, the others SHALL still be, and the member SHALL be told and keep those selected. Changing the
tab, the filters or the search SHALL start the selection again.

#### Scenario: Stop several links
- **WHEN** a member picks a link to a folder and one to a calendar, picks Stop and confirms
- **THEN** both stop working and leave the list

#### Scenario: Only me for several
- **WHEN** a member picks a list and a folder that Family sees, and picks Only me
- **THEN** the others see neither any more, and one Undo shares both again

#### Scenario: The same people for several
- **WHEN** a member picks two items, picks Change who sees it and one person
- **THEN** that person sees both, and the others neither

#### Scenario: One fails
- **WHEN** one of three picked links can't be stopped
- **THEN** the two others are, and the page says so and keeps the third one picked

#### Scenario: Not a manager
- **WHEN** a child picks links of theirs that wait for approval
- **THEN** the page doesn't offer to approve them
