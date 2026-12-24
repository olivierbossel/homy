## MODIFIED Requirements

### Requirement: Files as folders
The system SHALL show a member the household's files as folders laid out like connected storages:
spaces first (`shared` for the Family space, then members by name, then `spaces/<name>` for shared
spaces), then in each space Photos, Documents, Files and the Inbox:
`<space>/Photos/<album>/<sub-album…>` for photos filed in an album,
`<space>/Photos/<year>/<month>` for other photos, `<space>/Documents/<folders…>`,
`<space>/Files/<folders…>` for the Files area and `<space>/Inbox` for items not filed yet. Every
space the member may see SHALL be listed with its apps and its Files area, and empty albums,
Documents folders and Files folders SHALL be listed too. In Photos, year and month folders (and
albums named like them) SHALL come first, newest first, then albums by name. Only files in spaces
the member may see, and in apps that are turned on, SHALL appear. Clashing names in one folder
SHALL get ` (2)`, ` (3)`… Each folder SHALL show its file count and size, whether every file in it
is encrypted, the storages its files are on, what it is (shared spaces, space, app, album, date or
folder) and whether the member may change what is in it. Each file SHALL carry when it was added
and last changed, and whether the member may change it.

#### Scenario: Browse to a month of photos
- **WHEN** a member opens Files, then shared, Photos, the year and the month a photo was added
- **THEN** the photo is listed with its size and the storage it is on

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

#### Scenario: A shared space
- **WHEN** a member opens `spaces`, then a shared space they only read
- **THEN** the space opens, and it and its files are marked as not changeable by them, while the
  space's editors may change them

#### Scenario: Apps that are off
- **WHEN** the household turns Photos and Documents off
- **THEN** their folders disappear from Files, and the Files area stays

#### Scenario: Unknown folder
- **WHEN** a member asks for a folder that isn't there or they can't see, or a path with `..`
- **THEN** the API answers 404 or 400

## ADDED Requirements

### Requirement: Files area
The system SHALL keep plain folders and files of any type in each space's Files area
(`<space>/Files/…`), laid out the same way on connected storages. A member SHALL make folders and
upload files there (whole folders too, their sub-folders made on the way) in spaces they edit.
A member whose uploads need a guardian's approval SHALL NOT put Files items in another space.

#### Scenario: A folder and an upload
- **WHEN** a member makes `Plans` in `shared/Files` and uploads `notes.txt` into it
- **THEN** `shared/Files/Plans/notes.txt` is listed and downloads as uploaded

#### Scenario: A folder upload
- **WHEN** a member uploads `Trip/day 1/plan.md` into `shared/Files`
- **THEN** `Trip` and `day 1` are made and the file is in them

#### Scenario: Read-only space
- **WHEN** a member who only reads a space uploads or makes a folder there
- **THEN** the API answers 403

### Requirement: Changes made through Files
The system SHALL let a member rename, move, copy and make folders anywhere in Files they may
change, doing what the target folder stands for: in the Files area a plain file, in Documents a
document, in Photos a photo (only images and videos). Within an app, a move SHALL be the app's own
(a document changes folder, a photo its album, an album its parent). A copy SHALL be an
independent item sharing the stored bytes; a photo copied into an album SHALL be added to it.
A new folder SHALL be a Files folder, a Documents folder or an album by where it is made. Photos
and Inbox files SHALL keep their names; albums and months SHALL stay in Photos; spaces and app
folders SHALL NOT be moved, renamed or deleted; the Inbox SHALL only receive. Copying out of a
space SHALL need only to see it; anything else SHALL need to edit it. Each answer SHALL list what
was done (`from`, `to`, Trash items), so the page can undo it.

#### Scenario: Into Documents and back
- **WHEN** a member copies `shared/Files/notes.txt` into `shared/Documents`, then moves that
  document into their own Files area
- **THEN** the first makes a document titled `notes`, and the second removes it from Documents
  and lists it as a plain file in their Files area with the same content

#### Scenario: A photo into an album
- **WHEN** a member moves a photo from its month folder into `shared/Photos/Trips`
- **THEN** Trips becomes its album

#### Scenario: Refused
- **WHEN** a member moves an album to the Files area, puts a text file in an album, or renames a
  photo
- **THEN** the API answers 400 with the reason

#### Scenario: A folder into itself
- **WHEN** a member moves a folder into one of its own sub-folders
- **THEN** the API answers 400

### Requirement: Name clashes
When names are already taken in the target folder, the system SHALL do nothing and list them
unless the member chose what to do for all of them: keep both (the new one gets ` (2)`), replace
(the one already there goes to the Trash) or skip.

#### Scenario: Asked once
- **WHEN** a member drags `a.txt` into a folder that has an `a.txt`
- **THEN** a dialog lists `a.txt` and, with Keep both, the folder holds `a.txt` and `a (2).txt`

### Requirement: Trash
The system SHALL put what a member deletes from Files in the Trash instead of deleting it: Files
items, and photos, documents, albums and Documents folders, which remember what they were. A
member SHALL see the Trash of the spaces they edit, restore items where they were (or at the top
of their app when that folder is gone), delete items for good and empty the Trash. Items SHALL be
deleted for good after 30 days. Trashed items SHALL NOT be listed in Files.

#### Scenario: Restore an album
- **WHEN** a member deletes an album holding a photo, then restores it from the Trash
- **THEN** the album is back with its photo

#### Scenario: Undo
- **WHEN** a member deletes a file and chooses Undo in the toast
- **THEN** the file is back where it was

#### Scenario: Someone else's Trash
- **WHEN** a member who only reads a space asks to restore an item deleted there
- **THEN** the API answers 403, and the item isn't in their Trash

### Requirement: ZIP files
The system SHALL pack files and folders into a ZIP file in a Files folder, and unpack a ZIP file of
the Files area into a new folder next to it, skipping paths that leave it.

#### Scenario: Pack and unpack
- **WHEN** a member compresses `Trip` into `Trip.zip`, then extracts it
- **THEN** `Trip (2)/Trip/day 1/` holds the same files

### Requirement: File manager actions
The Files page SHALL offer cut, copy, paste, rename, compress, extract, move to Trash and new
folder in context menus (right click, long press) and in each pane's "…" menu, only where the
member may do them; keys Cmd/Ctrl-C, -X, -V, F2, Delete or Cmd-Backspace, Cmd/Ctrl-Shift-N and
Cmd/Ctrl-Z; drag and drop of items between panes and onto folders (Alt copies) and of files from
the computer; an Upload menu for files and folders; a toast with Undo after each change; and a
Trash view.

#### Scenario: Copy and paste with the keyboard
- **WHEN** a member selects a file, presses Cmd/Ctrl-C, opens another folder and presses
  Cmd/Ctrl-V
- **THEN** a copy is listed there

#### Scenario: Drag between panes
- **WHEN** a member drags a file from the first pane onto the second
- **THEN** it moves to the second pane's folder

#### Scenario: A read-only member
- **WHEN** a member right-clicks a file in a space they only read
- **THEN** the menu offers Copy but not Cut, Rename or Move to Trash, and there is no Upload button
