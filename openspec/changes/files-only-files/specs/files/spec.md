## MODIFIED Requirements

### Requirement: Files as folders
The system SHALL show a member the household's files as folders: at the top the spaces they
selected (their own, Family, the shared spaces by name, then children's), then the files and folders of
each space's Files area. Photos, documents and Inbox items SHALL NOT be shown, counted or found there:
they have their own apps. The app SHALL show each space under the name it has everywhere else
(Mine, Family, "Parents", "Léa's space") with who sees it, never under its folder's name on a storage.

#### Scenario: The top of Files
- **WHEN** a member who selected Mine, Family and the shared space "Parents" opens Files
- **THEN** Mine, Family and Parents are listed, in that order, each saying who sees it

#### Scenario: A child's space
- **WHEN** a parent who didn't select their child's space opens Files
- **THEN** it is not listed, and it is, as "Léa's space", once they select it

#### Scenario: A space opens on its files
- **WHEN** Family holds a photo, a document and a file in its Files area, and a member opens it in Files
- **THEN** only the file is listed

#### Scenario: Unknown folder
- **WHEN** a member asks for a folder that isn't there or they can't see, or a path with `..`
- **THEN** the API answers 404 or 400

### Requirement: Paths in Files
Paths in Files SHALL be `<space>/Photos/<album>/<sub-album…>` for photos filed in an album,
`<space>/Photos/<year>/<month>` for other photos, `<space>/Documents/<folders…>`,
`<space>/Files/<folders…>` for the Files area and `<space>/Inbox` for items not filed yet. In a
path, `<space>` is the space's folder on a storage: `shared` for Family, the member's name for a
personal space, `spaces/<name>` for a shared space. The app SHALL show paths with the spaces' own
names, SHALL accept both when a path is typed, and SHALL treat a space and its Files area as one
step from the top. A path outside of the Files area SHALL open the Files area of its space.

#### Scenario: Browse to a month of photos
- **WHEN** a member opens `shared/Photos`, the year and the month a photo was added on a mounted drive
- **THEN** the photo is listed

#### Scenario: A link to photos
- **WHEN** a member opens `/files?path=shared/Photos/2026`
- **THEN** the files of the Family space are listed

#### Scenario: Type a path
- **WHEN** a member types `Family`, or `shared/Files`, as the path of a pane
- **THEN** the Files area of the Family space opens

#### Scenario: Up from a shared space
- **WHEN** a member goes up from "Parents"
- **THEN** the top of Files opens with Parents selected

### Requirement: What Files lists
Every space the member selected SHALL be listed in Files, even with no files yet, and empty Files
folders SHALL be listed too. By its path, the API SHALL also list a space's apps, as on a mounted drive:
empty albums, Documents folders and Files folders SHALL be listed too. In Photos, year and month
folders (and albums named like them) SHALL come first, newest first, then albums by name. Only
files in spaces the member may see, and in apps that are turned on, SHALL appear. A folder of a space
the member sees but didn't select SHALL still open by its path.

#### Scenario: Browse an album
- **WHEN** photos are filed in Trips by year and month, and Trips also holds an empty album
- **THEN** `shared/Photos/Trips` lists its year albums, newest first, then the empty album

#### Scenario: Every space has its Files area
- **WHEN** a member opens Family in a household with nothing in it yet
- **THEN** it is empty, and takes new files and folders

#### Scenario: Private spaces stay private
- **WHEN** the owner opens Files
- **THEN** `shared` is listed and a member's private space is not, while that member sees both
  `shared` and their own

#### Scenario: A link into a space that isn't selected
- **WHEN** a member opens a link to a folder of "Parents", which they are in but didn't select
- **THEN** the folder opens

#### Scenario: Apps that are off
- **WHEN** the household turns Photos and Documents off
- **THEN** their folders disappear from the drive, and the Files area stays

### Requirement: Folder downloads
The system SHALL download a folder, or the Files area of every space the member selected, as a ZIP whose entry names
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

### Requirement: File manager views
The Files page SHALL show a folder tree (in a sheet on phones), the current folder in a List view
(sortable by name, kind, size and date), an Icons view (thumbnails, three sizes) or a Columns
view (the folders on the way down, side by side, ending with a preview of the selected file).
Each pane SHALL have back, forward and up, a breadcrumb that can be typed into, and keep its view
in the URL and on the device.

#### Scenario: Switch views
- **WHEN** a member opens a folder of pictures and chooses Icons, then Columns
- **THEN** the pictures show as thumbnails, then the folders above show as columns

### Requirement: Selection and keyboard
A member SHALL select items with Cmd/Ctrl-click, extend with Shift-click or Shift-arrows, draw a
rectangle in Icons, select all, or tick items in Select mode, on any screen. The keyboard SHALL move
between items, open them (Enter), go up (Backspace), show Quick Look (Space), and list its shortcuts
(`?`). Each item, the pane's background and each breadcrumb segment SHALL open a context menu, and
the same actions SHALL be in each pane's "…" menu.

#### Scenario: Range selection
- **WHEN** a member Cmd/Ctrl-clicks one file and Shift-clicks another
- **THEN** both and the files between them are selected, and the download button offers them as
  one ZIP

#### Scenario: Back up a folder
- **WHEN** a member presses Backspace in `Pictures`, in `House`
- **THEN** `House` opens with `Pictures` selected

### Requirement: Info panel
An info panel, closed until the member asks for it (Details in Options) and then kept as they left
it, SHALL describe the selection: for a file, its kind, type, size, dates, storage, encryption,
whether the member may change it and its path; for a folder, its
content and storages; for several items, their count and size; with nothing selected, the current
folder.

#### Scenario: Read only
- **WHEN** a member selects a file in a shared space they only read
- **THEN** the info panel says Read only, and says the editors of the space may change it

### Requirement: Quick Look
Quick Look SHALL preview images, PDFs, videos, audio and text up to 1 MB, with previous and next through the
files of the folder, and a download. Files it can't preview SHALL say so.

#### Scenario: Next file
- **WHEN** a member opens Quick Look on an image and presses the right arrow
- **THEN** the next file of the folder is shown, with its position

### Requirement: Split view
On large screens a member SHALL open a second pane, side by side or one above the other, each with
its own folder, view, history and selection; a folder's menu SHALL open it in the other pane.

#### Scenario: Open in the other pane
- **WHEN** a member chooses "Open in the other pane" on the folder `Papers`
- **THEN** a second pane shows `Papers` next to the first, and the URL keeps both

### Requirement: File manager actions
The Files page SHALL offer cut, copy, paste, rename, compress, extract, move to Trash and new folder
in context menus (right click, long press) and in each pane's "…" menu, only where the member may do
them; keys Cmd/Ctrl-C, -X, -V, F2, Delete or Cmd-Backspace, Cmd/Ctrl-Shift-N and Cmd/Ctrl-Z; drag
and drop of items between panes and onto folders (Alt copies) and of files from the computer; a
toast with Undo after each change; and a Trash view. What is dropped or pasted on a space SHALL go in
its Files area.

#### Scenario: Copy and paste with the keyboard
- **WHEN** a member selects a file, presses Cmd/Ctrl-C, opens another folder and presses
  Cmd/Ctrl-V
- **THEN** a copy is listed there

#### Scenario: Drag between panes
- **WHEN** a member drags a file from the first pane onto the second
- **THEN** it moves to the second pane's folder

#### Scenario: A read-only member
- **WHEN** a member right-clicks a file in a space they only read
- **THEN** the menu offers Copy but not Cut, Rename or Move to Trash, and there is no Add button

### Requirement: Favorites in Files
The system SHALL let each member pin folders and files of the Files area as favorites, shown at the top of the folder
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
in Files, and list those of the Files area of the selected spaces newest first with where they are. A member SHALL only record files they
may see.

#### Scenario: An opened file is recent
- **WHEN** a member opens a file in Quick Look, then opens Recents
- **THEN** the file is listed first

### Requirement: Share links
The system SHALL let a member make a link to a file, an album, a Documents folder or a Files
folder they see, that anyone holding it can open without an account. A link MAY expire, MAY ask
for a password, and MAY forbid downloads (files are then only shown). The Files page SHALL offer it for the files and folders
it shows. The member SHALL be able to
copy the link again and stop it; a household manager SHALL be able to see and stop every link.

#### Scenario: A password first
- **WHEN** a visitor opens a link with a password and gives a wrong one
- **THEN** nothing is shown until they give the right one

#### Scenario: Downloads off
- **WHEN** a link forbids downloads
- **THEN** its files are shown but not downloaded, and its folders can't be downloaded as ZIP

### Requirement: Files over WebDAV
The system SHALL serve Files over WebDAV at `/dav/files/`, with the same paths, access and operations as
the app, and also the Photos, Documents and Inbox folders of each space, to members signing in with their email and an app password. A
member SHALL list, read, upload, make folders, rename, move, copy and delete (to the Trash) what
they could in the app, and SHALL be refused (403) what the app refuses. Guests SHALL be refused.

#### Scenario: Mount and list
- **WHEN** a member opens `/dav/files/shared/` with PROPFIND
- **THEN** Photos, Documents and Files are listed as folders

#### Scenario: Read-only space
- **WHEN** a member with read-only access to a space PUTs a file there
- **THEN** the answer is 403

#### Scenario: Private files
- **WHEN** a member asks for another member's private folder
- **THEN** the answer is 404

## REMOVED Requirements

### Requirement: Search in Files
**Reason**: Files no longer shows documents, so it no longer searches their text.
**Migration**: Search the text of documents in the Documents app. Replaced by "Search the Files area".

## ADDED Requirements

### Requirement: Search the Files area
The system SHALL let a member search the Files area by words: folders and files whose name holds every
word, ignoring case and accents. Only
items in the spaces the member selected SHALL be found, or in the folder searched whatever its
space. Spaces themselves SHALL NOT be results. A search MAY be limited to a folder and to a kind of item
(folder, image, video, audio, PDF, text, spreadsheet, archive, other). Each result SHALL show where
it is.

#### Scenario: Find by name
- **WHEN** a member searches "ete" and a Files folder is named "Été 2026"
- **THEN** the folder is found, with its location

#### Scenario: Other apps
- **WHEN** a member searches a word that is in the name of a photo and of a document
- **THEN** neither is found in Files

#### Scenario: Private items stay private
- **WHEN** a member searches a word in the name of another member's private file
- **THEN** that file is not found

#### Scenario: Search a folder only
- **WHEN** a member searches within `shared/Files`
- **THEN** only items under that folder are found
