## MODIFIED Requirements

### Requirement: Files as folders
The system SHALL show a member the household's files as folders: at the top the spaces they
selected (their own, Family, the shared spaces by name, then children's), then in each space Photos,
Documents, Files and the Inbox. The app SHALL show each space under the name it has everywhere else
(Mine, Family, "Parents", "Léa's space") with who sees it, never under its folder's name on a storage.

#### Scenario: The top of Files
- **WHEN** a member who selected Mine, Family and the shared space "Parents" opens Files
- **THEN** Mine, Family and Parents are listed, in that order, each saying who sees it

#### Scenario: A child's space
- **WHEN** a parent who didn't select their child's space opens Files
- **THEN** it is not listed, and it is, as "Léa's space", once they select it

#### Scenario: Unknown folder
- **WHEN** a member asks for a folder that isn't there or they can't see, or a path with `..`
- **THEN** the API answers 404 or 400

### Requirement: Paths in Files
Paths in Files SHALL be `<space>/Photos/<album>/<sub-album…>` for photos filed in an album,
`<space>/Photos/<year>/<month>` for other photos, `<space>/Documents/<folders…>`,
`<space>/Files/<folders…>` for the Files area and `<space>/Inbox` for items not filed yet. In a
path, `<space>` is the space's folder on a storage: `shared` for Family, the member's name for a
personal space, `spaces/<name>` for a shared space. The app SHALL show paths with the spaces' own
names, SHALL accept both when a path is typed, and SHALL treat a space as one step from the top.

#### Scenario: Browse to a month of photos
- **WHEN** a member opens Files, then shared, Photos, the year and the month a photo was added
- **THEN** the photo is listed with its size and the storage it is on

#### Scenario: Type a path
- **WHEN** a member types `Family/Files`, or `shared/Files`, as the path of a pane
- **THEN** the Files area of the Family space opens

#### Scenario: Up from a shared space
- **WHEN** a member goes up from "Parents"
- **THEN** the top of Files opens with Parents selected

### Requirement: What Files lists
Every space the member selected SHALL be listed in Files with its apps and its Files area, and
empty albums, Documents folders and Files folders SHALL be listed too. In Photos, year and month
folders (and albums named like them) SHALL come first, newest first, then albums by name. Only
files in spaces the member may see, and in apps that are turned on, SHALL appear. A folder of a space
the member sees but didn't select SHALL still open by its path.

#### Scenario: Browse an album
- **WHEN** photos are filed in Trips by year and month, and Trips also holds an empty album
- **THEN** `shared/Photos/Trips` lists its year albums, newest first, then the empty album

#### Scenario: Every space has its Files area
- **WHEN** a member opens `shared` in a household with nothing in it yet
- **THEN** Photos, Documents and Files are listed, and Files takes new things from them

#### Scenario: Private spaces stay private
- **WHEN** the owner opens Files
- **THEN** `shared` is listed and a member's private space is not, while that member sees both
  `shared` and their own

#### Scenario: A link into a space that isn't selected
- **WHEN** a member opens a link to a folder of "Parents", which they are in but didn't select
- **THEN** the folder opens

#### Scenario: Apps that are off
- **WHEN** the household turns Photos and Documents off
- **THEN** their folders disappear from Files, and the Files area stays

### Requirement: Details of folders and files
Clashing names in one folder of Files SHALL get ` (2)`, ` (3)`… Each folder SHALL show its file
count and size, whether every file in it is encrypted, the storages its files are on, what it is
(shared spaces, space, app, album, date or folder) and whether the member may change what is in
it. Each file SHALL carry when it was added and last changed, and whether the member may change
it.

#### Scenario: A shared space
- **WHEN** a member opens a shared space they only read
- **THEN** the space opens, and it and its files are marked as not changeable by them, while the
  space's editors may change them

### Requirement: Folder downloads
The system SHALL download a folder, or everything in the spaces the member selected, as a ZIP whose entry names
start at that folder, and a selection of files and folders as one ZIP whose entries start at each
item's name, named after the item when there is one and after their folder otherwise. Encrypted
files SHALL be decrypted. A file that can't be read SHALL be left out and named in
`Missing files.txt`.

#### Scenario: Download a folder
- **WHEN** a member downloads shared/Photos as a ZIP
- **THEN** the archive is `Photos.zip` with entries like `Photos/2026/12/garden.png`

#### Scenario: Download a selection
- **WHEN** a member selects two photos of December and downloads them
- **THEN** the archive is `12.zip` with the two photos at its top

#### Scenario: A selection with something out of reach
- **WHEN** a member asks for a selection with a file they can't see, or the top of Files
- **THEN** the API answers 404 or 400

#### Scenario: Encrypted files
- **WHEN** a member downloads a folder of encrypted files
- **THEN** the files in the ZIP are the original, decrypted bytes

### Requirement: Trash
The system SHALL put what a member deletes from Files in the Trash instead of deleting it: Files
items, and photos, documents, albums and Documents folders, which remember what they were. A
member SHALL see the Trash of the selected spaces they edit, restore items where they were (or at the top
of their app when that folder is gone), delete items for good and empty the Trash. Items SHALL be
deleted for good after 30 days. Trashed items SHALL NOT be listed in Files.

#### Scenario: Restore an album
- **WHEN** a member deletes an album holding a photo, then restores it from the Trash
- **THEN** the album is back with its photo

#### Scenario: Undo
- **WHEN** a member deletes a file and chooses Undo in the toast
- **THEN** the file is back where it was

#### Scenario: Empty only what is listed
- **WHEN** a member empties the Trash while "Parents", which has an item in the Trash, is not selected
- **THEN** that item stays, and is listed again once they select "Parents"

#### Scenario: Someone else's Trash
- **WHEN** a member who only reads a space asks to restore an item deleted there
- **THEN** the API answers 403, and the item isn't in their Trash

### Requirement: Search in Files
The system SHALL let a member search Files by words: folders and files whose name holds every word,
ignoring case and accents, and, when the Documents app is on, documents whose text matches. Only
items in the spaces the member selected SHALL be found, or in the folder searched whatever its
space. Spaces themselves SHALL NOT be results. A search MAY be limited to a folder and to a kind of item
(folder, image, video, audio, PDF, text, spreadsheet, archive, other). Each result SHALL show where
it is, and documents found by their text SHALL say so.

#### Scenario: Find by name
- **WHEN** a member searches "ete" and a Files folder is named "Été 2026"
- **THEN** the folder is found, with its location

#### Scenario: Find a document by its text
- **WHEN** a member searches a word that is only in the text of a document
- **THEN** the document is found and marked as found in its text

#### Scenario: Private items stay private
- **WHEN** a member searches a word in the name of another member's private file
- **THEN** that file is not found

#### Scenario: Search a folder only
- **WHEN** a member searches within `shared/Files`
- **THEN** only items under that folder are found

### Requirement: Favorites in Files
The system SHALL let each member pin folders and files as favorites, shown at the top of the folder
tree in the order they were pinned. A favorite SHALL follow its item when it is moved or renamed,
and SHALL disappear while the item is in the Trash, while its space is not selected, or when the
member can no longer see it. Favorites
SHALL be each member's own.

#### Scenario: A moved folder stays pinned
- **WHEN** a member pins a Files folder, then moves it into another folder
- **THEN** the favorite opens the folder at its new place

#### Scenario: Pin a file
- **WHEN** a member opens a pinned file from Favorites
- **THEN** its folder opens with the file selected

### Requirement: Recent files
The system SHALL remember, for each member, the last 50 files they opened, downloaded or uploaded
in Files, and list those of the selected spaces newest first with where they are. A member SHALL only record files they
may see.

#### Scenario: An opened file is recent
- **WHEN** a member opens a file in Quick Look, then opens Recents
- **THEN** the file is listed first
