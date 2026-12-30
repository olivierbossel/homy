## ADDED Requirements

### Requirement: Built-in and external apps
A household's apps SHALL be the built-in ones and the external ones its owner installed. The list of built-in apps SHALL
stay fixed, and the id of an external app SHALL never be that of a built-in one. In Household settings → Apps, both SHALL be
listed, the external ones apart. Navigation, the palette and Today SHALL show the external apps a member has after the
built-in ones.

#### Scenario: The catalog stays
- **WHEN** a household installs an external app and a member requests `GET /api/apps/catalog`
- **THEN** the response lists the built-in apps only

#### Scenario: Turned off
- **WHEN** the owner turns an external app off
- **THEN** it leaves the navigation, the palette, Today and the assistant for every member, and its address says it is turned off

#### Scenario: Id of a built-in app
- **WHEN** a package in the repository has the id `calendar`
- **THEN** the tests fail
