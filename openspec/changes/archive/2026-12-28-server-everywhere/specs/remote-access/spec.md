## ADDED Requirements

### Requirement: Found on the home network
Unless turned off (`--discovery off`), a server that other devices can reach SHALL announce itself on the local network by
mDNS (`_homy._tcp`) with its port, an id, its version and its name: the one its owner chose, else the computer's. It
SHALL never announce anything about a household, and SHALL take the announcement back when it stops.

#### Scenario: A server at home
- **WHEN** a server named "Maison" starts on the home network
- **THEN** a device of that network finds "Maison" with its address and port

#### Scenario: Only this computer
- **WHEN** the server listens to its own computer only
- **THEN** it announces nothing
