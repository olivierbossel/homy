## MODIFIED Requirements

### Requirement: The database stays private
The built-in Postgres SHALL accept connections only from the same machine: it SHALL NOT be reachable from a network, and
its password SHALL be generated on first start and kept in the data folder, readable only by the user running Homy.
It SHALL be reached through a Unix socket, or on Windows through a free port of 127.0.0.1.

#### Scenario: No network access
- **WHEN** another machine on the network tries to reach the built-in Postgres
- **THEN** there is no port to connect to

#### Scenario: Another account of a Windows computer
- **WHEN** another user of the computer opens the data folder
- **THEN** they can't read the database's files nor its password
