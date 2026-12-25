## MODIFIED Requirements

### Requirement: Documents settings
The household SHALL have Documents settings that only the owner and admins change and every
member can read:
- filing preset (Standard, by year only, off)
- folder language
- creating missing folders
- a folder rule per kind: a path of up to 5 folders with `{year}`, `{person}` and `{issuer}`; an
  empty rule keeps the kind out of folders
- automatic tags (issuer, year, reuse existing tags, maximum)
- duplicate warning
- default scan colour

Each member SHALL have their own preferences:
- documents they send in a chat are filed when Homy is sure, or always wait in their Inbox
- their scan colour (else the household's)
- whether a scanned page's outline is looked for
- the list order without a search (document date, date added, title)
- whether the folder tree is shown

A folder rule's field SHALL list the tokens it accepts, each with what it stands for, when the
admin types `{` or uses the field's button. Typing on SHALL filter the list by token and label,
whatever the case and accents. Picking a token, by keyboard or pointer, SHALL write it at the
caret without saving the rule.

#### Scenario: A member can't change the household's settings
- **WHEN** a member who is not an admin changes the Documents settings
- **THEN** the server answers 403, and the app shows the settings read-only

#### Scenario: An invalid rule
- **WHEN** an admin saves a rule with an unknown placeholder or more than 5 folders
- **THEN** the change is refused

#### Scenario: Preferences are one member's
- **WHEN** a member sorts by title and hides the folder tree
- **THEN** other members' lists are unchanged

#### Scenario: Scanning without outline detection
- **WHEN** a member who turned page outline detection off adds a photo to a scan
- **THEN** the whole photo is the page, in the member's scan colour

#### Scenario: Picking a token
- **WHEN** an admin types `Contrats/{`, then `ye`, and presses Enter
- **THEN** the list goes from every token to `{year}` only, the field holds `Contrats/{year}`, and
  the rule is saved once the admin leaves the field

#### Scenario: Closing the list
- **WHEN** an admin presses Escape while the tokens are listed
- **THEN** the list closes and the field keeps its text
