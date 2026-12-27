## MODIFIED Requirements

### Requirement: App settings pages
An app MAY offer a household settings component, shown in Household settings to the owner and
admins while the app is on. It MAY also offer a personal preferences component, shown in Settings
to every member. The app's gear SHALL open the member's preferences in a drawer over the app, and
each of the two SHALL link to the other when the member may open it.

#### Scenario: Link from Settings → Apps
- **WHEN** the owner opens Household settings → Apps and Photos is on
- **THEN** a "Photos settings" link opens Household settings → Photos

#### Scenario: The gear opens my preferences
- **WHEN** the owner uses the gear in Photos
- **THEN** a drawer opens beside Photos with their own preferences and a link to the household's
  Photos settings page; a plain member gets no such link
