## ADDED Requirements

### Requirement: Bills live in spaces
A bill SHALL belong to a space like any other item. A bill filed from a member's inbox SHALL go to
the space the member picks, Family by default, and a bill in a personal or shared space SHALL be
counted only for the members who see it, in due lists, Today and the assistant.

#### Scenario: A private bill
- **WHEN** a member files their own phone bill to their personal space
- **THEN** other adults get 404 for it and it is not in their list of what is due
