# storage Specification

## Purpose
Lets a household keep its files on storages of its own, choose what goes where, encrypt them, and
bring in folders that already exist.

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
Files on a connected storage SHALL be stored under readable paths below the storage's folder,
grouped by space first and app second: `<space>/Photos/<album>/<sub-album…>/<name>` for a photo
filed in an album, `<space>/Photos/<year>/<month>/<name>` for other photos,
`<space>/Documents/<folders>/<title>.<ext>`, `<space>/Inbox/<name>`, where `<space>` is `shared`
for the Family space or the member's name (`<name> (member)` for a member named "shared").

#### Scenario: A photo in a readable folder
- **WHEN** photos are routed to a storage and a photo is added to the Family space
- **THEN** it appears at `shared/Photos/<year>/<month>/<file name>` and the app still shows it

#### Scenario: A member's own files
- **WHEN** Ana Keller adds a document to her own space and documents are routed to a storage
- **THEN** it appears under `Ana Keller/Documents/`

### Requirement: Thumbnails and other files on a storage
A connected storage SHALL hold thumbnails, video posters and playable copies of videos under
`.homy/thumbs/…`, and files with no other path as `shared/Other/<name>`. A Live Photo's motion
SHALL sit next to its still, under its own name.

#### Scenario: A Live Photo on a storage
- **WHEN** a Live Photo `IMG_0002` is routed to a storage
- **THEN** `IMG_0002.png` and `IMG_0002.MOV` are in the same month folder

### Requirement: Album paths on a storage
A photo SHALL use its album path on a storage only when every album on it is in the Family space
or the photo owner's own space.

#### Scenario: A photo in an album folder
- **WHEN** a Family photo taken in May 2025 is filed in Trips with `%year/%month`
- **THEN** it moves to `shared/Photos/Trips/2025/05/<file name>`, and to
  `shared/Photos/Voyages/2025/05/` once Trips is renamed Voyages

#### Scenario: Another member's album name
- **WHEN** a Family photo is filed in Ana's private album
- **THEN** it stays in `shared/Photos/<year>/<month>/`

### Requirement: Safe names on a storage
File names on a storage SHALL be cleaned of characters storages refuse, and a taken name SHALL get
" (2)", " (3)"… Homy SHALL never overwrite a file it didn't write.

#### Scenario: Same name twice
- **WHEN** two documents get the same path
- **THEN** the second is stored with " (2)" before its extension

### Requirement: Files follow the readable layout
Files already on a storage SHALL move to the readable layout, and SHALL move again when their
album is renamed, moved or deleted.

#### Scenario: Rename follows
- **WHEN** a document on a storage is renamed or filed in another folder
- **THEN** its file is moved to the new path and the old path is gone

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

### Requirement: Import existing folders
The system SHALL let a household owner import a folder of a connected storage into Photos or
Documents, in the Family space or a member's space, without copying its files. Each supported file
SHALL become a photo or a document processed by the usual pipelines. Hidden files, NAS system
folders and the storage's own Homy folder SHALL be skipped. Only owners SHALL manage imports.

#### Scenario: Import a photo library
- **WHEN** the owner imports `photo` from a storage holding `photo/2019/lake.png` and `photo/2019/notes.txt`
- **THEN** lake.png appears in Photos with a thumbnail, the text file is skipped, and the file stays
  at `photo/2019/lake.png` on the storage with nothing copied under the Homy folder

#### Scenario: Documents keep their folders
- **WHEN** the owner imports `scans` holding `scans/Taxes/2025 return.txt` into a member's space
- **THEN** the member has the document "2025 return" in the folder `scans/Taxes`, and the owner
  doesn't see it

#### Scenario: Homy's own folder
- **WHEN** the owner tries to import `Homy/Photos`
- **THEN** the API answers 400

#### Scenario: Members
- **WHEN** a member who isn't the owner tries to import a folder
- **THEN** the API answers 403

### Requirement: Rescans
The system SHALL scan imported folders every hour and on demand. New files SHALL be added, files
whose size or modification time changed SHALL be processed again, and files gone from the storage
SHALL leave Homy, except when a folder that had files lists empty, which SHALL leave its items as
they are.

#### Scenario: A new photo on the NAS
- **WHEN** a photo is added to an imported folder and the owner clicks "Scan now"
- **THEN** it appears in Photos

#### Scenario: Unmounted share
- **WHEN** an imported folder lists empty after having files
- **THEN** its items stay and the import says the folder looks empty

### Requirement: Imported files belong to the household
The system SHALL never move, rename or encrypt imported files. Deleting an imported item in Homy
SHALL hide it for good and keep the file, unless the import is set to delete files on the storage,
in which case the file SHALL be deleted. Removing an import SHALL take its items out of Homy and
keep the files. A storage with imports SHALL NOT be removable.

#### Scenario: Delete in Homy
- **WHEN** a member deletes an imported photo and the folder is scanned again
- **THEN** the file is still on the storage and the photo doesn't come back

#### Scenario: Delete files too
- **WHEN** the import is set to delete files on the storage and a member deletes an imported document
- **THEN** the file is deleted on the storage

#### Scenario: Remove an import
- **WHEN** the owner removes an import
- **THEN** its photos or documents leave Homy, the files stay, and the storage can then be removed

### Requirement: Folder explorer
The household owner SHALL be able to pick a storage's folder in an explorer that lists folders one
level at a time, when importing a folder and when choosing where Homy keeps its files, including
before the storage is saved. Hidden files and NAS system folders SHALL be left out. Typing a path
SHALL stay possible.

#### Scenario: Pick a folder to import
- **WHEN** the owner browses a storage from the import dialog, opens `photo` and chooses `2019`
- **THEN** the folder field holds `photo/2019`

#### Scenario: Homy's own folder
- **WHEN** the owner browses a storage to import a folder
- **THEN** the folder where Homy keeps its files is shown but can't be chosen

#### Scenario: A storage not saved yet
- **WHEN** the owner browses from the form of a storage that isn't saved
- **THEN** its folders are listed with the settings typed so far, under the same rules as connecting it, and nothing is saved

#### Scenario: Editing a storage
- **WHEN** the owner browses while editing a storage without typing its password again
- **THEN** the stored password is used and never returned

#### Scenario: Make a folder
- **WHEN** the owner makes a folder while choosing where Homy keeps its files
- **THEN** the folder is made on the storage and opened

#### Scenario: Members
- **WHEN** a member who isn't the owner lists a storage's folders
- **THEN** the API answers 403

### Requirement: Browsing the server's folders
An installation admin who owns the household SHALL be able to browse the folders under
`HOMY_STORAGE_ROOTS` and make folders in them. Nothing outside them SHALL be listed or made, links
included.

#### Scenario: A link out of the allowed folders
- **WHEN** an allowed folder holds a link to a folder outside `HOMY_STORAGE_ROOTS`
- **THEN** the link isn't listed and opening it answers 400

#### Scenario: Not an admin
- **WHEN** an owner who isn't an installation admin browses the server's folders
- **THEN** the API answers 403
