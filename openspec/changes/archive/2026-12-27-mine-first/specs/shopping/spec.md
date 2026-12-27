## MODIFIED Requirements

### Requirement: Private shopping lists
A shopping list SHALL be created in the space the member picks, else in the space
their new items go to (their own unless they chose Family). A
private list and its items SHALL be visible only to its owner and, for a child, their guardians;
adding to a list that is not visible SHALL answer 404.

#### Scenario: A child's wish list
- **WHEN** a child creates a private list and another adult member lists shopping lists
- **THEN** the list is not included, and adding an item to it answers 404
