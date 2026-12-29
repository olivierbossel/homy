## ADDED Requirements

### Requirement: The open album is in the address
The address of an open album SHALL be `/photos/<id>`, with the album's id, so that reloading, going back and opening a bookmark lead to
it. Choosing an album SHALL add a step to the history. An address that names an album the member can't
see SHALL lead to all photos and say that the album isn't there.

#### Scenario: Back to the album
- **WHEN** a member opens an album, goes to Calendar and goes back
- **THEN** the album is open

#### Scenario: From album to album
- **WHEN** a member opens Grèce, then Naxos, and goes back
- **THEN** Grèce is open

#### Scenario: A deleted album
- **WHEN** a member opens the bookmark of a deleted album
- **THEN** all photos show, and a message says the album isn't there any more
