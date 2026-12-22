# spaces Specification

## Purpose
TBD - created by archiving change personal-spaces. Update Purpose after archive.

## Requirements

### Requirement: Personal and Family spaces
Documents, folders, events, shopping lists and inbox items SHALL belong either to the Family space
(visible to every member) or to one member's own space. An item in a member's space SHALL be
visible only to that member, and, when the member has a child profile, to the household owner and
admins. An item that is not visible SHALL answer 404.

#### Scenario: Another adult cannot see a private document
- **WHEN** a member uploads a document to their own space and another adult, the owner included, opens it
- **THEN** the server answers 404

#### Scenario: The owner supervises a child
- **WHEN** a child saves a document to their own space
- **THEN** the household owner can open it and sees it in their list

### Requirement: Space filter and moving items
Lists of documents and events SHALL accept a space filter: all visible items, the member's own
space, or the Family space. The owner of a visible item SHALL be able to move it between their own
space and the Family space; its file moves with it.

#### Scenario: Sharing a private document
- **WHEN** a member moves their private document to the Family space
- **THEN** every member can open it

### Requirement: Moving to Family may need approval
Moving a document or photo to Family SHALL ask for approval instead when the member moving it needs
approval; a guardian moving a child's item SHALL share it directly.

#### Scenario: Child moves their document
- **WHEN** a child with approval on moves their own document to Family
- **THEN** it stays theirs, marked waiting, and appears in the guardian's approvals
