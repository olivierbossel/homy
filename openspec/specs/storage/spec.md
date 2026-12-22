# storage Specification

## Purpose
TBD - created by archiving change storage-locations. Update Purpose after archive.

## Requirements

### Requirement: Connected storages
A household owner SHALL be able to connect storages of kind S3-compatible, WebDAV, SFTP or SMB,
and an installation admin SHALL also be able to connect a folder on the server under
`HOMY_STORAGE_ROOTS`. The connection SHALL be tested before a storage is saved, and its secrets
SHALL be stored encrypted with the server key and never returned.

#### Scenario: Connect a storage
- **WHEN** the owner submits settings that reach a working storage
- **THEN** the storage is saved with status ok and its response lists which secrets are stored, never their values

#### Scenario: A storage that doesn't answer
- **WHEN** the owner submits settings for a storage that can't be reached
- **THEN** the API answers 400 with a message starting "Couldn't connect" and nothing is saved

#### Scenario: Folders are for admins under the allowed roots
- **WHEN** an owner who isn't an installation admin, or a path outside `HOMY_STORAGE_ROOTS`, is used for a folder storage
- **THEN** the API answers 403 or 400

#### Scenario: Members don't manage storage
- **WHEN** a member who isn't the owner calls the storage API
- **THEN** the API answers 403 and the app shows no Storage tab

### Requirement: Installation controls
The installation settings SHALL say who may connect storages (owners, admins only, or no one)
and whether storages may be on private networks.

#### Scenario: Connected storage turned off
- **WHEN** an admin sets external storage to off
- **THEN** connecting a storage answers 403 and the storage overview says it isn't allowed

#### Scenario: Private networks refused
- **WHEN** private networks are not allowed and a storage's host resolves to a private or loopback address
- **THEN** the API answers 400 saying the host is on a private network

### Requirement: Routes
The owner SHALL route each kind of data (photos, documents, inbox, thumbnails, everything else)
to a storage or the Homy server. Data without a route SHALL follow "everything else", except
thumbnails, which stay on the Homy server unless routed.

#### Scenario: New files follow the route
- **WHEN** documents are routed to a storage and a document is uploaded
- **THEN** it is saved on the Homy server first and then moved to the storage

#### Scenario: Existing files move on request
- **WHEN** the owner asks to move existing files
- **THEN** every file is moved to where its route points and the overview reports the pending moves

### Requirement: Readable layout
Files on a connected storage SHALL be stored under readable paths below the storage's folder:
`Photos/<space>/<year>/<month>/<name>`, `Documents/<space>/<folders>/<title>.<ext>`,
`Inbox/<space>/<name>`, `.homy/thumbs/…` for thumbnails, `Other/<name>` otherwise. Names SHALL
be cleaned of characters storages refuse, and a taken name SHALL get " (2)", " (3)"… Homy SHALL
never overwrite a file it didn't write.

#### Scenario: A photo in a readable folder
- **WHEN** photos are routed to a storage and a photo is added
- **THEN** it appears at `Photos/Family/<year>/<month>/<file name>` and the app still shows it

#### Scenario: Rename follows
- **WHEN** a document on a storage is renamed or filed in another folder
- **THEN** its file is moved to the new path and the old path is gone

#### Scenario: Same name twice
- **WHEN** two documents get the same path
- **THEN** the second is stored with " (2)" before its extension

### Requirement: Availability
A file on a storage that can't be reached SHALL answer 503 with a message saying the storage
can't be reached. Uploads SHALL keep working, the file waiting on the Homy server. Storages SHALL
be checked every 10 minutes and on request, and waiting moves SHALL resume when a storage is back.

#### Scenario: Storage down
- **WHEN** the storage holding a file can't be reached
- **THEN** opening the file answers 503 and a check marks the storage unreachable

#### Scenario: Storage back
- **WHEN** a check finds the storage reachable again
- **THEN** its status is ok and waiting files move to it

### Requirement: Removing a storage
A storage SHALL NOT be removed while files are on it. The owner SHALL be able to empty it, which
stops routing data to it and moves its files where their routes now point. Removing it SHALL not
delete anything on the storage.

#### Scenario: Remove after emptying
- **WHEN** the owner empties a storage and its files have moved
- **THEN** removing it succeeds and the files are readable from the Homy server

### Requirement: Encrypted storages
A storage SHALL optionally encrypt every file Homy puts on it, in the age format, keeping the
readable path with `.age` appended. Homy SHALL keep reading these files transparently. Turning
encryption on or off SHALL re-encrypt or decrypt the files already on the storage.

#### Scenario: Files on an encrypted storage
- **WHEN** a document is stored on a storage that encrypts
- **THEN** the storage holds `<path>.age` starting with the age header and not the content, and downloading the document returns the original bytes

#### Scenario: Encryption turned off
- **WHEN** the owner turns encryption off for a storage
- **THEN** its files are decrypted in place and the `.age` names are gone

### Requirement: Encrypted private spaces
A household SHALL optionally encrypt its members' private files wherever they are stored,
including on the Homy server. New private files SHALL be encrypted before they are first written,
and a private file shared with the family SHALL be decrypted.

#### Scenario: Private files on the server
- **WHEN** the owner turns on private-space encryption
- **THEN** existing private files are encrypted, Family files are not, and new private uploads are never stored in the clear

### Requirement: Key export
The owner SHALL be able to export a storage's key or the private-spaces key after entering their
password, as an age secret key that decrypts the files with the `age` tool.

#### Scenario: Export with the password
- **WHEN** the owner gives the right password
- **THEN** the API returns an `AGE-SECRET-KEY-1…` key that decrypts the stored files

#### Scenario: Wrong password
- **WHEN** the password is wrong
- **THEN** the API answers 403
