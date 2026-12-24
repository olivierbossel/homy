## ADDED Requirements

### Requirement: Proton Mail through Proton Mail Bridge
Homy SHALL offer a Proton Mail preset for mail. Its servers SHALL be Proton Mail Bridge's on the
machine Homy runs on (IMAP 127.0.0.1:1143, SMTP 127.0.0.1:1025), and the member MAY change them.
The connect form SHALL ask for the Bridge password and link to Proton's Bridge setup page.

A plain connection to a mail server on this machine SHALL use STARTTLS when the server offers
it, accepting the server's own certificate. When the server refuses STARTTLS, the connection
SHALL stay plain.

#### Scenario: Connect Proton Mail
- **WHEN** a member picks Proton Mail, enters their address and Bridge password, and Bridge
  listens on another port that the member enters
- **THEN** Homy logs in to Bridge on 127.0.0.1 and saves a mail connection

#### Scenario: Bridge offers STARTTLS
- **WHEN** the local server answers STARTTLS with a self-signed certificate
- **THEN** Homy logs in over TLS

#### Scenario: Local server without STARTTLS
- **WHEN** the local server refuses STARTTLS
- **THEN** Homy logs in over the plain connection
