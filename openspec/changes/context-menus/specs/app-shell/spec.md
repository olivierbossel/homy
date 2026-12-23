## ADDED Requirements

### Requirement: Item context menus
Every item a member acts on SHALL open a menu of its actions by right click on desktop and by a
long press on touch screens, and the same actions SHALL stay reachable without it (the item's own
buttons, or a "…" button) for keyboard and screen-reader users. A long press SHALL NOT also open the
item. Actions a member may not take SHALL not be offered.

#### Scenario: Remove a shopping item by right click
- **WHEN** a member right-clicks a shopping item and picks Remove
- **THEN** the item leaves the list

#### Scenario: Long press on a phone
- **WHEN** a member holds a finger on a shopping item
- **THEN** its menu opens and the item does not open

#### Scenario: Keyboard path
- **WHEN** a member uses the item's "…" button
- **THEN** the same actions are offered

#### Scenario: Only allowed actions
- **WHEN** a member who is not owner or admin opens a photo's menu
- **THEN** Compress is not offered
