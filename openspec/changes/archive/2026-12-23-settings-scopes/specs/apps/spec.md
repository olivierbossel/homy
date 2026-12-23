## MODIFIED Requirements

### Requirement: App settings
An app SHALL be able to store settings for the whole household and for each member, as one document
per household, app and optional member, read with defaults for anything missing or unreadable and
validated before it is saved. An app MAY offer a household settings component, shown in Household
settings to the owner and admins while the app is on. It MAY also offer a personal preferences
component, shown in Settings to every member. The app's gear SHALL open the member's preferences,
and each of the two SHALL link to the other when the member may open it.

#### Scenario: Missing setting
- **WHEN** an app reads settings that were saved before a new setting existed
- **THEN** the new setting has its default value

#### Scenario: Link from Settings → Apps
- **WHEN** the owner opens Household settings → Apps and Photos is on
- **THEN** a "Photos settings" link opens Household settings → Photos

#### Scenario: The gear opens my preferences
- **WHEN** the owner uses the gear in Photos
- **THEN** Settings → Photos opens with their own preferences and a link to the household's Photos
  settings; a plain member gets no such link
