## ADDED Requirements

### Requirement: Years of photos
The development dataset SHALL hold a few hundred different photos over four years, with places, in the
members' own Spaces and in Family, trips having an album. They SHALL NOT be in git: the seed SHALL download
them once and keep them for the next seeds. When some can't be downloaded, the seed SHALL say so and go on.

#### Scenario: A long timeline
- **WHEN** Olivier opens Photos on fresh development data
- **THEN** the timeline goes back about four years, and Duplicates doesn't fill up with them

#### Scenario: No network
- **WHEN** `pnpm dev:seed` runs without a network on a computer that never seeded
- **THEN** it warns that the library photos are missing, and everything else is there
