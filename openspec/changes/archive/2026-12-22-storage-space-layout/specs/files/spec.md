## MODIFIED Requirements

### Requirement: Files as folders
The system SHALL show a member the household's files as folders laid out like connected storages:
spaces first (`shared` for the Family space, then members by name), then apps:
`<space>/Photos/<year>/<month>`, `<space>/Documents/<folders…>` and `<space>/Inbox` for items
not filed yet. Only files in spaces the member may see, and in apps that are turned on, SHALL
appear. Clashing names in one folder SHALL get ` (2)`, ` (3)`… Each folder SHALL show its file
count and size, whether every file in it is encrypted, and the storages its files are on.

#### Scenario: Browse to a month of photos
- **WHEN** a member opens Files, then shared, Photos, the year and the month a photo was added
- **THEN** the photo is listed with its size and the storage it is on

#### Scenario: Private spaces stay private
- **WHEN** the owner opens Files
- **THEN** `shared` is listed and a member's private space is not, while that member sees both
  `shared` and their own

#### Scenario: Apps that are off
- **WHEN** the household turns Documents off
- **THEN** the Documents folders disappear from Files

#### Scenario: Unknown folder
- **WHEN** a member asks for a folder that holds nothing they can see, or a path with `..`
- **THEN** the API answers 404 or 400

### Requirement: Folder downloads
The system SHALL download a folder, or everything the member can see, as a ZIP whose entry names
start at that folder. Encrypted files SHALL be decrypted. A file that can't be read SHALL be left
out and named in `Missing files.txt`.

#### Scenario: Download a folder
- **WHEN** a member downloads shared/Photos as a ZIP
- **THEN** the archive is `Photos.zip` with entries like `Photos/2026/12/garden.png`

#### Scenario: Encrypted files
- **WHEN** a member downloads a folder of encrypted files
- **THEN** the files in the ZIP are the original, decrypted bytes
