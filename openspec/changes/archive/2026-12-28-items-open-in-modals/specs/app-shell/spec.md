## ADDED Requirements

### Requirement: Items open over the content
What a member opens to read or edit SHALL open in a modal, centred on the page's content and not on the window.
On a phone it SHALL be a sheet that floats at the bottom of the screen, above the on-screen keyboard. When its
content is longer than the window it SHALL scroll inside, with its title and its buttons in view. Drawers SHALL
only be used for what is read or used alongside the page.

#### Scenario: A contact on a computer
- **WHEN** a member opens a contact
- **THEN** it is in a modal in the middle of the content, with the sidebar beside it

#### Scenario: An event on a phone
- **WHEN** a member opens an event on a phone
- **THEN** it is in a sheet that stands off the bottom and both sides of the screen

#### Scenario: A long form
- **WHEN** a member scrolls to the end of a contact's form
- **THEN** the contact's name and Save are still in view

### Requirement: Drawers float
Every drawer SHALL float over the page or beside its content: with at least 12px of space between it and each
edge of the window, clear of the edges the device keeps for itself, and with round corners on all sides. It
SHALL fit the window, and scroll inside when its content is longer.

#### Scenario: My settings on a computer
- **WHEN** a member opens the settings of an app from it
- **THEN** their drawer is on the right, with the page visible above, below and to the right of it

#### Scenario: More on a phone
- **WHEN** a member opens More on a phone
- **THEN** its drawer stands off the bottom and both sides of the screen

## REMOVED Requirements

### Requirement: Floating drawers
**Reason**: A contact is no longer in a drawer.
**Migration**: "Drawers float" keeps the rule for the drawers that stay; "Items open over the content" covers the rest.
