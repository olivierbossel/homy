# shopping Specification

## Purpose
Gives a household shopping lists that are quick to fill, sorted by aisle, and that remember what
it usually buys.

## Requirements

### Requirement: Shared lists and quick add
Members SHALL keep shared shopping lists. Adding free text SHALL create one item per comma- or
line-separated part, with its quantity extracted and an aisle assigned. Names already unchecked
on the list SHALL not be added twice.

#### Scenario: Add a sentence
- **WHEN** a member adds `lait, 2 kg pommes, oeufs x6` to an empty list
- **THEN** the list has "Lait" in dairy, "Pommes" with quantity "2 kg" in produce, and "Oeufs"
  with quantity "6" in dairy

#### Scenario: No duplicates
- **WHEN** "lait" is added again while "Lait" is unchecked
- **THEN** the list still has one "Lait"

### Requirement: Aisles remembered
When a member changes an item's aisle, the household's choice SHALL apply to that name from then
on.

#### Scenario: Re-file an item
- **WHEN** "Tofu" is moved to "meat & fish" and later added again
- **THEN** the new item is in "meat & fish"

### Requirement: Clearing and staples
Clearing a list SHALL remove its checked items and count them in the purchase history.
Suggestions SHALL list the most often bought items that are not on the list.

#### Scenario: Staples
- **WHEN** "Pain" has been bought three times and "Beurre" once, and neither is on the list
- **THEN** suggestions start with "Pain", then "Beurre"

### Requirement: Private shopping lists
A shopping list SHALL be created in the space the member picks, else in the space
their new items go to (their own unless they chose Family). A
private list and its items SHALL be visible only to its owner and, for a child, their guardians;
adding to a list that is not visible SHALL answer 404.

#### Scenario: A child's wish list
- **WHEN** a child creates a private list and another adult member lists shopping lists
- **THEN** the list is not included, and adding an item to it answers 404
