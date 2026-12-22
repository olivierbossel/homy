## ADDED Requirements

### Requirement: Shell follows enabled apps
The navigation, mobile dock, "More" sheet, command palette and Today SHALL only show enabled apps.
Settings SHALL have an Apps tab: editable for the owner, read-only for other members.

#### Scenario: Owner turns Budget off
- **WHEN** the owner turns Budget off in Settings → Apps
- **THEN** Budget leaves the navigation, the palette and Today without reloading the app
