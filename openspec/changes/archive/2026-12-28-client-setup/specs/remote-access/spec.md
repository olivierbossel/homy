## MODIFIED Requirements

### Requirement: Apps reach Homy from anywhere
The desktop and mobile apps SHALL keep the pairing code of the server they are signed in to. At
start, when the network comes back and when the app returns to the foreground, they SHALL use the
server's address when it answers and the tunnel otherwise. Setting an app up SHALL accept a
pairing code instead of an address. The QR code in Remote access SHALL be a `homy://connect` link with the
pairing code; apps SHALL still read a QR code that is a bare pairing code. A browser SHALL say that pairing codes work
in the apps.

#### Scenario: Leaving home
- **WHEN** a paired app no longer reaches the server's LAN address
- **THEN** it opens the tunnel and its requests go through it

#### Scenario: Back home
- **WHEN** the server's address answers again
- **THEN** the app closes the tunnel and uses the address

#### Scenario: A phone away from home
- **WHEN** a person scans the QR code with the app's camera away from home
- **THEN** the app reaches the server through the tunnel and shows its name for confirmation
