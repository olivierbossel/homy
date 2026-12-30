## ADDED Requirements

### Requirement: Records of external apps in an archive
An archive SHALL hold the records of external apps under the same scopes as other items, with the manifest of each app and
without its code. On import, records of an app that the household doesn't have SHALL be kept aside, seen by nobody, until the owner
installs an app with that id. An import SHALL NOT install an app or grant a permission. Records that don't fit the installed app's
fields or its limit SHALL be skipped and reported.

#### Scenario: App already installed
- **WHEN** a member imports an archive with 40 readings into a household that has the app
- **THEN** the 40 readings are in their own space

#### Scenario: App not installed
- **WHEN** a member imports the archive and the household doesn't have the app
- **THEN** the report says that 40 records wait for it, and they appear once the owner installs it

#### Scenario: Someone else's private records
- **WHEN** a member exports with every item they can see
- **THEN** the archive holds no record from another adult's own space
