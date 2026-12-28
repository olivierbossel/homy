## ADDED Requirements

### Requirement: Android's home network permission
Where Android keeps apps off the home network until the member allows it (Android 17 and later), the app SHALL ask when it
first needs it: when it looks for servers, when it checks an address at home, and when it opens with a server at home already
saved. It SHALL NOT ask for public addresses or the tunnel. Refused, it SHALL say what to allow and keep the other ways to a
server.

#### Scenario: Refused, then an address
- **WHEN** a member refuses the permission and then enters `192.168.1.20`
- **THEN** the setup had said what to allow, and the system asks again before the address is checked

#### Scenario: A phone that moves to Android 17
- **WHEN** a signed-in member opens the app after the update, with a server at home
- **THEN** the system asks, and Today loads as soon as the member allows it
