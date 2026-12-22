## MODIFIED Requirements

### Requirement: Files as folders
The system SHALL show a member the household's files as folders laid out like connected storages:
spaces first (`shared` for the Family space, then members by name), then apps:
`<space>/Photos/<album>/<sub-album…>` for photos filed in an album, `<space>/Photos/<year>/<month>`
for other photos, `<space>/Documents/<folders…>` and `<space>/Inbox` for items not filed yet. In
Photos, year and month folders SHALL come first, newest first, then albums by name. Only files in
spaces the member may see, and in apps that are turned on, SHALL appear. Clashing names in one
folder SHALL get ` (2)`, ` (3)`… Each folder SHALL show its file count and size, whether every
file in it is encrypted, and the storages its files are on.

#### Scenario: Browse to a month of photos
- **WHEN** a member opens Files, then shared, Photos, the year and the month a photo was added
- **THEN** the photo is listed with its size and the storage it is on

#### Scenario: Browse an album
- **WHEN** photos are filed in Trips by year and month
- **THEN** `shared/Photos/Trips` lists its year folders, newest first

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
