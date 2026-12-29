## MODIFIED Requirements

### Requirement: What a share link shows
A share link SHALL show only its item and what is inside it, as its creator sees it now: it SHALL
stop working while the item is in the Trash, when its creator can no longer see it or leaves the
household, when it expires and when it is stopped. A link made by a member whose uploads need
approval SHALL work only once a guardian approves it.

#### Scenario: Open a shared folder
- **WHEN** a visitor opens a link to a folder
- **THEN** they browse its files and sub-folders, and nothing outside it

#### Scenario: Stopped
- **WHEN** the member stops a link
- **THEN** opening it says the link doesn't work

#### Scenario: In the Trash
- **WHEN** the shared item goes to the Trash
- **THEN** the link stops working, and works again once the item is restored

#### Scenario: A child's link
- **WHEN** a child makes a link
- **THEN** it doesn't work until a guardian approves it on the Shared page

### Requirement: Name a share link
A member SHALL be able to give their share link a name of at most 100 characters, when making it or
later, without changing its address. The system SHALL show the name in place of the item's wherever it
lists the link to members and to visitors who opened it, and SHALL NOT say it while the link asks for
its password. Names given while they were private SHALL stay unseen by visitors.

#### Scenario: Tell two links apart
- **WHEN** a member makes two links to an album, "Grandparents" and "Friends"
- **THEN** the share window and the Shared page list them under these names

#### Scenario: A visitor opens a named link
- **WHEN** a visitor opens the link "Plans for the builder" to a folder
- **THEN** they see that name at the top

#### Scenario: Take the name away
- **WHEN** a member empties the name of a link
- **THEN** the link is listed and opened under the name of its item, at the same address

## ADDED Requirements

### Requirement: Delete a link that is over
The member who made a link to files, documents or an album, or a household manager, SHALL be able to delete it for good once it
no longer works. A link that still works SHALL be stopped first.

#### Scenario: Still working
- **WHEN** a member asks to delete a link that works
- **THEN** the system refuses, and the link still works

#### Scenario: Stopped
- **WHEN** a member deletes a link they stopped
- **THEN** no list of links shows it any more
