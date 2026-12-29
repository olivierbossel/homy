## ADDED Requirements

### Requirement: Pictures of people
Wherever a member picks a person, the app SHALL show the person's picture at the left of their name: the photo of the
contact card linked to them that the member sees, or else their initials.

#### Scenario: Assign a task
- **WHEN** a member opens the choice of who does a task, and Ana's contact card has a photo
- **THEN** Ana's photo is at the left of her name, and the others have their initials

#### Scenario: Invite with the keyboard
- **WHEN** a member types the start of a name in the guests of an event, then presses the down arrow and Enter
- **THEN** that member is invited

### Requirement: Destructive actions are red
Every action that takes something away (delete, remove, reject, decline, revoke, disconnect, leave, stop) SHALL be red
at rest, in buttons and in menus. Actions that only close or put off SHALL NOT be.

#### Scenario: The Inbox
- **WHEN** a member sees what waits in the Inbox
- **THEN** Reject is red, and Accept and Edit are not
