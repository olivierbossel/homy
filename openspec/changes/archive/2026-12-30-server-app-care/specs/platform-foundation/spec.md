## MODIFIED Requirements

### Requirement: A server run by a program
With `--managed`, the server SHALL write what happens to it as one JSON object a line on stdout (starting, ready with its
addresses, tunnel, backup, why it could not start), SHALL take commands on stdin (stop, tunnel, backup, and activity, which it
answers with how long ago someone last changed something), and SHALL stop cleanly when stdin closes.

#### Scenario: The program dies
- **WHEN** the program that runs the server is killed
- **THEN** the server stops, and its database with it

#### Scenario: The port is taken
- **WHEN** another program listens on the port
- **THEN** the server says so with the reason `port`, before it touches the database
