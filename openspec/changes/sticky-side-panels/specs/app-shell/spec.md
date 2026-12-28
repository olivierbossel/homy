## ADDED Requirements

### Requirement: Side panels stay in view
On a wide window, a panel beside the content of a page (the folders of Documents, the list of the Inbox, the
sections of the settings…) SHALL stay in view while the content scrolls, below the slim bar when there is one.
When it is taller than the window it SHALL scroll by itself. On a phone it SHALL stay part of the page.

#### Scenario: Reading a long document in the Inbox
- **WHEN** a member scrolls down an item of the Inbox on a computer
- **THEN** the list of items stays beside it, and another one is a click away

#### Scenario: Many settings in a small window
- **WHEN** the sections of the settings don't fit the height of the window
- **THEN** their panel scrolls, down to the last section, without moving the page
