## ADDED Requirements

### Requirement: Translate a document
A member SHALL be able to translate the text of a document they can see, from the document and from its
menu, to the language they use the app in or another one offered. The translation SHALL be kept beside
the original, which SHALL NOT change, and everyone who can see the document SHALL be able to read it.
Homy SHALL translate in the background, show how far it is, and show the parts already translated.
Asking for a language already translated SHALL return that translation. A member SHALL be able to have
it made again, and to delete it when they may change the document. A document longer than what Homy
translates SHALL say where the translation stops.

#### Scenario: A letter in German
- **WHEN** a member who uses the app in French opens a German letter and chooses Translate
- **THEN** its French translation shows next to the original text, and stays there the next time

#### Scenario: Someone else asks
- **WHEN** another member who can see the document asks for the same language
- **THEN** they get the translation already made, and nothing is sent to an AI

#### Scenario: Not theirs to see
- **WHEN** a member asks for the translation of a document in another member's own space
- **THEN** the answer is 404

#### Scenario: Nothing to translate
- **WHEN** a member translates a document in which Homy found no text
- **THEN** the request is refused, saying the document has no text

#### Scenario: Translation is off
- **WHEN** translation is off for the household
- **THEN** the document says it isn't set up, with a link to the setting for owners and admins, and
  translations made before can still be read

#### Scenario: The document is read again
- **WHEN** a document's text changes after it was translated
- **THEN** the translation says it is out of date and offers to make it again

#### Scenario: It fails
- **WHEN** the AI doesn't answer after several tries
- **THEN** the translation says it failed, keeps the parts it has, and can be tried again
