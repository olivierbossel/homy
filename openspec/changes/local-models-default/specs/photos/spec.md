## MODIFIED Requirements

### Requirement: Analysis after a change
When a photo analysis choice changes, or a local model the household uses, by choice or by default,
finishes downloading, the photos not yet analysed with the current choices SHALL be analysed in
batches. A photo a member kept as a photo SHALL NOT be taken for a document again.

#### Scenario: Choice changed
- **WHEN** the owner turns captions on with a provider while photos are already in the library
- **THEN** those photos are described in the background and the count reaches all of them

#### Scenario: Default model arrives
- **WHEN** a default model finishes downloading in a household that chose nothing
- **THEN** its photos are analysed with it
