## ADDED Requirements

### Requirement: Owner chooses the household's apps
Only the household owner SHALL change which apps are on, through
`PUT /api/households/current/apps`. The household returned by `/api/me` SHALL include its enabled
apps and whether the owner has chosen them yet.

#### Scenario: Member tries to change apps
- **WHEN** an admin or member calls `PUT /api/households/current/apps`
- **THEN** the server answers 403

#### Scenario: First run
- **WHEN** a new household is created
- **THEN** every app is on, `apps_setup_done` is false, and the owner is shown a "Choose your apps"
  step; saving it sets `apps_setup_done` to true
