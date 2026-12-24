## 1. Preset
- [x] 1.1 Proton Mail in the catalog: mail only, IMAP 127.0.0.1:1143, SMTP 127.0.0.1:1025, help link
- [x] 1.2 Local preset servers default to no TLS
- [x] 1.3 Connect form: "Bridge password" and Bridge hint for Proton (EN/FR)

## 2. Local STARTTLS
- [x] 2.1 IMAP: on a plain local connection, STARTTLS when offered, any certificate; plain when refused
- [x] 2.2 SMTP: opportunistic STARTTLS with any certificate on a local server

## 3. Tests
- [x] 3.1 Unit: local IMAP server with and without STARTTLS (self-signed certificate)
- [x] 3.2 Integration: Proton offered with Bridge's servers; connecting on another port works
- [x] 3.3 e2e: a member connects Proton Mail through the form
