# files Specification

## Purpose
TBD - created by archiving change files-view. Update Purpose after archive.

## Requirements

### Requirement: Files as folders
The system SHALL show a member the household's files as folders laid out like connected storages:
spaces first (`shared` for the Family space, then members by name, then `spaces/<name>` for shared
spaces), then apps: `<space>/Photos/<album>/<sub-album…>` for photos filed in an album,
`<space>/Photos/<year>/<month>` for other photos, `<space>/Documents/<folders…>` and
`<space>/Inbox` for items not filed yet. In Photos, year and month folders SHALL come first,
newest first, then albums by name. Only files in spaces the member may see, and in apps that are
turned on, SHALL appear. Clashing names in one folder SHALL get ` (2)`, ` (3)`… Each folder SHALL
show its file count and size, whether every file in it is encrypted, the storages its files are
on, what it is (shared spaces, space, app, album, date or folder) and whether the member may
change what is in it. Each file SHALL carry when it was added and last changed, and whether the
member may change it.

#### Scenario: Browse to a month of photos
- **WHEN** a member opens Files, then shared, Photos, the year and the month a photo was added
- **THEN** the photo is listed with its size and the storage it is on

#### Scenario: Browse an album
- **WHEN** photos are filed in Trips by year and month
- **THEN** `shared/Photos/Trips` lists its year folders, newest first, as date folders

#### Scenario: Private spaces stay private
- **WHEN** the owner opens Files
- **THEN** `shared` is listed and a member's private space is not, while that member sees both
  `shared` and their own

#### Scenario: A shared space
- **WHEN** a member opens `spaces`, then a shared space they only read
- **THEN** the space opens, and it and its files are marked as not changeable by them, while the
  space's editors may change them

#### Scenario: Apps that are off
- **WHEN** the household turns Documents off
- **THEN** the Documents folders disappear from Files

#### Scenario: Unknown folder
- **WHEN** a member asks for a folder that holds nothing they can see, or a path with `..`
- **THEN** the API answers 404 or 400

### Requirement: Folder downloads
The system SHALL download a folder, or everything the member can see, as a ZIP whose entry names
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

### Requirement: Single files
The system SHALL open one file of the Files view in a preview, with a download under its Files
name, and SHALL answer 404 for a file the member may not see.

#### Scenario: Someone else's private file
- **WHEN** the owner asks for a file in a member's private space by id
- **THEN** the API answers 404

### Requirement: No Files view for guests
Guests SHALL NOT see Files in the navigation, and the Files API SHALL answer 403 to them.

#### Scenario: Guest
- **WHEN** a guest opens `/files`
- **THEN** they are sent to Today, and `GET /files/tree` answers 403

### Requirement: File manager views
The Files page SHALL show a folder tree (in a sheet on phones), the current folder in a List view
(sortable by name, kind, size and date), an Icons view (thumbnails, three sizes) or a Columns
view (the folders on the way down, side by side, ending with a preview of the selected file).
Each pane SHALL have back, forward and up, a breadcrumb that can be typed into, and keep its view
in the URL and on the device.

#### Scenario: Switch views
- **WHEN** a member opens a month of photos and chooses Icons, then Columns
- **THEN** the photos show as thumbnails, then the folders above the month show as columns

### Requirement: Selection and keyboard
A member SHALL select items with a click, add with Cmd/Ctrl-click, extend with Shift-click or
Shift-arrows, draw a rectangle in Icons, select all, or tick items in Select mode on touch
screens. The keyboard SHALL move between items, open them (Enter), go up (Backspace), show Quick
Look (Space), and list its shortcuts (`?`). Each item, the pane's background and each breadcrumb
segment SHALL open a context menu, and the same actions SHALL be in each pane's "…" menu.

#### Scenario: Range selection
- **WHEN** a member clicks one photo and Shift-clicks another
- **THEN** both and the photos between them are selected, and the download button offers them as
  one ZIP

#### Scenario: Back up a folder
- **WHEN** a member presses Backspace in a month folder
- **THEN** the year folder opens with the month selected

### Requirement: Info panel
An info panel SHALL describe the selection: for a file, its kind, type, size, dates, storage,
encryption, whether the member may change it, its path, and for a document its tags and date;
for a folder, its content and storages; for several items, their count and size; with nothing
selected, the current folder. It SHALL link a photo to Photos and a document to Documents when
those apps are on.

#### Scenario: Read only
- **WHEN** a member selects a file in a shared space they only read
- **THEN** the info panel says Read only, and says the editors of the space may change it

### Requirement: Quick Look
Quick Look SHALL preview images (HEIC through a browser-friendly copy), PDFs, videos (the
playable copy of a phone video), audio and text up to 1 MB, with previous and next through the
files of the folder, and a download. Files it can't preview SHALL say so.

#### Scenario: Next file
- **WHEN** a member opens Quick Look on a photo and presses the right arrow
- **THEN** the next file of the folder is shown, with its position

### Requirement: Split view
On large screens a member SHALL open a second pane, side by side or one above the other, each with
its own folder, view, history and selection; a folder's menu SHALL open it in the other pane.

#### Scenario: Open in the other pane
- **WHEN** a member chooses "Open in the other pane" on Documents
- **THEN** a second pane shows Documents next to the first, and the URL keeps both

### Requirement: Thumbnails
The system SHALL give a small JPEG of a photo (its thumbnail, or a video's poster) and of other
JPEG, PNG and WebP images up to 30 MB, only for files the member can see, and answer 404 for others.

#### Scenario: A document image
- **WHEN** a member asks for the thumbnail of a PNG document they can see
- **THEN** a JPEG is returned, and another member who can't see it gets 404
