## ADDED Requirements

### Requirement: Photos app
Photos SHALL be an app of the registry: turned off for the household or a member, its routes
answer 404, its tool and Today card disappear, and the inbox no longer files to it.

#### Scenario: Turned off
- **WHEN** the owner turns Photos off
- **THEN** `GET /photos` answers 404
