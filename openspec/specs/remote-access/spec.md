# remote-access Specification

## Purpose
Lets members reach their Homy from anywhere, through a public address or a built-in tunnel, and
guides admins in setting it up and checking it.

## Requirements

### Requirement: Remote access settings
Installation admins SHALL have a Remote access area that shows how members reach Homy:
- at home;
- Homy apps from anywhere (the tunnel);
- browsers and other services (a public address).

#### Scenario: Three ways in
- **WHEN** an admin opens Remote access
- **THEN** it shows access at home, for the Homy apps from anywhere, and for browsers and other
  services

### Requirement: Changing remote access
The Remote access area SHALL set the public address, turn the tunnel on or off, and choose its
relay: n0's free public relays, the owner's own relay, or none. Values not set SHALL follow
`HOMY_PUBLIC_URL`, `HOMY_REMOTE_TUNNEL` and `HOMY_IROH_RELAY`, and the area SHALL say when the
address comes from the environment. Non-admins SHALL get 403.

#### Scenario: Set a domain
- **WHEN** an admin saves `Home.Example.net/` as the public address
- **THEN** it is stored as `https://home.example.net`

#### Scenario: Plain http or a path
- **WHEN** an admin saves `http://home.example.net` or `https://home.example.net/homy`
- **THEN** the response is 400

#### Scenario: Not an admin
- **WHEN** a member reads or changes the remote access settings
- **THEN** the response is 403

### Requirement: Public address in use
Sign-in redirects, invitation answer links and calendar addresses SHALL use the public address
set by an admin, else `HOMY_PUBLIC_URL`, else the request's origin.

#### Scenario: Google sign-in after setting a domain
- **WHEN** an admin set `https://home.example.net` and a member starts Google sign-in from a
  LAN address
- **THEN** the redirect URI is `https://home.example.net/api/calendar/oauth/callback`

### Requirement: Checking the public address
An admin SHALL be able to check the public address from the server. The check SHALL say whether
the domain resolves, whether an HTTPS connection opens, and whether the request reaches this Homy,
with what to fix for the first step that fails.

#### Scenario: Domain without a DNS record
- **WHEN** an admin checks a domain that does not resolve
- **THEN** the DNS step failed, the next steps are skipped, and the page says to add an A record

### Requirement: Setup guides
The Remote access area SHALL give an nginx server block written for the domain, with the
largest request size Homy accepts and the upstream the admin enters. It SHALL also give a Caddy
site, and the ways to get a public address without opening ports.

#### Scenario: nginx for a domain
- **WHEN** an admin saves `homy.example.org` and enters `192.168.1.20:8787` as Homy's address
- **THEN** the nginx block has `server_name homy.example.org;` and
  `proxy_pass http://192.168.1.20:8787;`

### Requirement: Certificates on demand
`GET /api/remote/tls-ask?domain=` SHALL answer 200 only for the host of the public address, so a
reverse proxy issuing certificates on demand gets one for that domain only.

#### Scenario: Another domain
- **WHEN** a proxy asks for a domain other than the public address's
- **THEN** the response is 404

### Requirement: Tunnel for the Homy apps
When the tunnel is on, the server SHALL run an iroh endpoint whose key is kept in the data
directory, and serve the whole API to each stream it accepts. Its pairing code (id, relay,
addresses) SHALL be shown to admins, as text and as a QR code, and given to any signed-in member.
Turning the tunnel off SHALL stop it, and turning it on again SHALL keep the same id.

#### Scenario: An app through the tunnel
- **WHEN** an app dials the pairing code
- **THEN** its requests reach the API through the tunnel, signed-in requests included

#### Scenario: Off and on again
- **WHEN** an admin turns the tunnel off and on
- **THEN** the endpoint id is the same, and members get no pairing code while it is off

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
