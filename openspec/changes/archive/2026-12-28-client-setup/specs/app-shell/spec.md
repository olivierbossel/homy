## MODIFIED Requirements

### Requirement: Server connection
An app that isn't served by its server SHALL guide a person step by step to it when none is configured: language, finding
the server, checking it, confirming its name and address, then signing in. It SHALL check the server through the health
endpoint before saving it. When the check fails it SHALL say which problem it is (no answer, not a Homy server,
certificate refused, plain `http` outside the home, too old) with what to do, and let the person try again. "Change
server" in Settings SHALL run the same steps, and sign the person out only once another server is confirmed.

#### Scenario: Unreachable server
- **WHEN** a person enters an address where nothing answers
- **THEN** the app says that nothing answers there, offers to try again, and does not save it

#### Scenario: Another program
- **WHEN** a web server that isn't Homy answers at the address
- **THEN** the app says that it isn't a Homy server

#### Scenario: A server with no account yet
- **WHEN** a person confirms a server where nobody has an account
- **THEN** the app opens the creation of the first account

#### Scenario: Plain http on the internet
- **WHEN** a person enters `http://` with an address outside their home network
- **THEN** the app refuses it and says that it needs `https`

## ADDED Requirements

### Requirement: Ways to find the server
The installed apps SHALL list the Homy servers of the home network with their names, SHALL accept an address or a
pairing code, and on phones and tablets SHALL scan a QR code. They SHALL open `homy://connect` links holding an address, a
pairing code and an invitation code. A link SHALL never hold a session, and the app SHALL contact nothing before the
person confirms what the link names.

#### Scenario: On the home network
- **WHEN** a person opens the app at home, where a server named "Maison" runs
- **THEN** "Maison" is in the list, and choosing it checks and shows it for confirmation

#### Scenario: An invitation
- **WHEN** a person opens a link with an address and an invitation code, and confirms
- **THEN** the account form has the code filled in

#### Scenario: A hostile link
- **WHEN** a web page opens a `homy://connect` link
- **THEN** the app shows the address and does nothing until the person confirms
