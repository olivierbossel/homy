# shopping Specification

## Purpose
TBD - created by archiving change shopping. Update Purpose after archive.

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
