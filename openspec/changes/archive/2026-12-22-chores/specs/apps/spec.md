## ADDED Requirements

### Requirement: Chores app
The platform SHALL offer Chores as a tenth app that the owner turns on or off; when off its
routes answer 404, its assistant tool and Today pill disappear, and its data is kept.

#### Scenario: Turning Chores off
- **WHEN** the owner turns Chores off
- **THEN** `/api/chores` answers 404 and Chores leaves the navigation
