## ADDED Requirements

### Requirement: Change a share link
A member SHALL be able to change how long their link works, its password and what it allows, without
changing its address.

#### Scenario: Another password
- **WHEN** a member changes the password of a link
- **THEN** its address is the same, and visitors who had the old password are asked for the new one

#### Scenario: A child opens a link further
- **WHEN** a child allows more on a link a guardian approved
- **THEN** the link waits for a guardian again

### Requirement: Password tries on a share link
The system SHALL limit how many wrong passwords can be given to a link in a few minutes.

#### Scenario: Too many wrong passwords
- **WHEN** ten wrong passwords were given to a link within five minutes
- **THEN** the next try is refused, and the visitor is asked to wait
