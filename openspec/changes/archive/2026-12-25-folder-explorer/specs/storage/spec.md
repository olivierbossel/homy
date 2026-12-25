## ADDED Requirements

### Requirement: Folder explorer
The household owner SHALL be able to pick a storage's folder in an explorer that lists folders one
level at a time, when importing a folder and when choosing where Homy keeps its files, including
before the storage is saved. Hidden files and NAS system folders SHALL be left out. Typing a path
SHALL stay possible.

#### Scenario: Pick a folder to import
- **WHEN** the owner browses a storage from the import dialog, opens `photo` and chooses `2019`
- **THEN** the folder field holds `photo/2019`

#### Scenario: Homy's own folder
- **WHEN** the owner browses a storage to import a folder
- **THEN** the folder where Homy keeps its files is shown but can't be chosen

#### Scenario: A storage not saved yet
- **WHEN** the owner browses from the form of a storage that isn't saved
- **THEN** its folders are listed with the settings typed so far, under the same rules as connecting it, and nothing is saved

#### Scenario: Editing a storage
- **WHEN** the owner browses while editing a storage without typing its password again
- **THEN** the stored password is used and never returned

#### Scenario: Make a folder
- **WHEN** the owner makes a folder while choosing where Homy keeps its files
- **THEN** the folder is made on the storage and opened

#### Scenario: Members
- **WHEN** a member who isn't the owner lists a storage's folders
- **THEN** the API answers 403

### Requirement: Browsing the server's folders
An installation admin who owns the household SHALL be able to browse the folders under
`HOMY_STORAGE_ROOTS` and make folders in them. Nothing outside them SHALL be listed or made, links
included.

#### Scenario: A link out of the allowed folders
- **WHEN** an allowed folder holds a link to a folder outside `HOMY_STORAGE_ROOTS`
- **THEN** the link isn't listed and opening it answers 400

#### Scenario: Not an admin
- **WHEN** an owner who isn't an installation admin browses the server's folders
- **THEN** the API answers 403
