## ADDED Requirements

### Requirement: App settings
An app SHALL be able to store settings for the whole household and for each member, as one document
per household, app and optional member, read with defaults for anything missing or unreadable and
validated before it is saved. An app MAY offer a settings component that Settings → Apps links to
while the app is on.

#### Scenario: Missing setting
- **WHEN** an app reads settings that were saved before a new setting existed
- **THEN** the new setting has its default value

#### Scenario: Link from Settings → Apps
- **WHEN** the owner opens Settings → Apps and Photos is on
- **THEN** a "Photos settings" link opens the settings in the Photos app
