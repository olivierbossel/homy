## ADDED Requirements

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
