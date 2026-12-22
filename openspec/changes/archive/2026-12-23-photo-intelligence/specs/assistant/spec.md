## ADDED Requirements

### Requirement: Photo search tool
With Photos on, the assistant SHALL have a read-only `search_photos` tool that searches like the
Photos search box (text, person, place, dates) and links the photos it finds. Called without input,
it SHALL list the named people and places it can search by.

#### Scenario: Photos of a person
- **WHEN** a member asks for photos of Léa and the assistant calls `search_photos` with the person
  Léa
- **THEN** the result lists Léa's photos and links to them
