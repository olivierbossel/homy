## ADDED Requirements

### Requirement: Phone backup offered once
After the first sign-in on a phone or tablet, the app SHALL offer to turn on Phone backup, and SHALL let the person skip
it. It SHALL offer it once per device.

#### Scenario: Not now
- **WHEN** a person skips the offer
- **THEN** Today opens, and signing in again on this phone doesn't offer it again
