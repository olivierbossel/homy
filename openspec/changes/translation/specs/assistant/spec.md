## ADDED Requirements

### Requirement: Translating documents through the assistant
The assistant SHALL have a tool that translates a document the member can see to a language, and gives
the translation when it is ready, in parts when it is long. While it is being made, the tool SHALL say
so and the assistant SHALL tell the member where to find it. The tool SHALL be absent when Documents is
off and for read-only access.

#### Scenario: Already translated
- **WHEN** a member asks what a German contract says and its French translation exists
- **THEN** the assistant can answer from that translation

#### Scenario: Not ready yet
- **WHEN** a member asks the assistant to translate a long document
- **THEN** the assistant says it is being translated and links the document
