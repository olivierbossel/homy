# files Specification

## Purpose
Shows everything a member may see as files and folders, and lets them manage, search and share it
like in a file manager, in the app or from a computer over WebDAV.

## Requirements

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
- **WHEN** a member opens a folder of pictures and chooses Icons, then Columns
- **THEN** the pictures show as thumbnails, then the folders above show as columns

### Requirement: Selection and keyboard
A member SHALL select items with Shift-click or Shift-arrows, draw a rectangle in Icons, select all, or
tick items in Select mode, on any screen. Cmd/Ctrl-click SHALL start Select mode with the item, and a selection SHALL
be draggable in it. The keyboard SHALL move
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
An info panel SHALL describe the selection: for a file, a small preview, its kind, type, size, folder,
space, dates, storage, encryption, whether the member may change it and its path, with a button that
opens it; for a folder, its content and storages; for several items, their count and size; with
nothing selected, the current folder.

#### Scenario: Read only
- **WHEN** a member selects a file in a shared space they only read
- **THEN** the info panel says Read only, and says who the space is shared with

#### Scenario: Open file
- **WHEN** a member clicks Open file in the info panel
- **THEN** the file shows in Quick Look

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

### Requirement: Thumbnails
The system SHALL give a small JPEG of a photo (its thumbnail, or a video's poster) and of other
JPEG, PNG and WebP images up to 30 MB, only for files the member can see, and answer 404 for others.

#### Scenario: A document image
- **WHEN** a member asks for the thumbnail of a PNG document they can see
- **THEN** a JPEG is returned, and another member who can't see it gets 404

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
document, in Photos a photo (only images and videos).

#### Scenario: Into Documents and back
- **WHEN** a member copies `shared/Files/notes.txt` into `shared/Documents`, then moves that
  document into their own Files area
- **THEN** the first makes a document titled `notes`, and the second removes it from Documents
  and lists it as a plain file in their Files area with the same content

### Requirement: Moves and copies in Files
Within an app, a move made in Files SHALL be the app's own (a document changes folder, a photo its
album, an album its parent). A copy SHALL be an independent item sharing the stored bytes; a photo
copied into an album SHALL be added to it. A new folder SHALL be a Files folder, a Documents
folder or an album by where it is made.

#### Scenario: A photo into an album
- **WHEN** a member moves a photo from its month folder into `shared/Photos/Trips`
- **THEN** Trips becomes its album

### Requirement: What Files may not change
In Files, photos and Inbox files SHALL keep their names; albums and months SHALL stay in Photos;
spaces and app folders SHALL NOT be moved, renamed or deleted; the Inbox SHALL only receive.
Copying out of a space SHALL need only to see it; anything else SHALL need to edit it.

#### Scenario: Refused
- **WHEN** a member moves an album to the Files area, puts a text file in an album, or renames a
  photo
- **THEN** the API answers 400 with the reason

#### Scenario: A folder into itself
- **WHEN** a member moves a folder into one of its own sub-folders
- **THEN** the API answers 400

### Requirement: Undoing changes made in Files
The answer to each change made in Files SHALL list what was done (`from`, `to`, Trash items), so
the page can undo it.

#### Scenario: Undo a move
- **WHEN** a member moves a file and then undoes it
- **THEN** the page moves the file back to where it was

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

### Requirement: ZIP files
The system SHALL pack files and folders into a ZIP file in a Files folder, and unpack a ZIP file of
the Files area into a new folder next to it, skipping paths that leave it.

#### Scenario: Pack and unpack
- **WHEN** a member compresses `Trip` into `Trip.zip`, then extracts it
- **THEN** `Trip (2)/Trip/day 1/` holds the same files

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

### Requirement: What a share link shows
A share link SHALL show only its item and what is inside it, as its creator sees it now: it SHALL
stop working while the item is in the Trash, when its creator can no longer see it or leaves the
household, when it expires and when it is stopped. A link made by a member whose uploads need
approval SHALL work only once a guardian approves it.

#### Scenario: Open a shared folder
- **WHEN** a visitor opens a link to a folder
- **THEN** they browse its files and sub-folders, and nothing outside it

#### Scenario: Stopped
- **WHEN** the member stops a link
- **THEN** opening it says the link doesn't work

#### Scenario: In the Trash
- **WHEN** the shared item goes to the Trash
- **THEN** the link stops working, and works again once the item is restored

#### Scenario: A child's link
- **WHEN** a child makes a link
- **THEN** it doesn't work until a guardian approves it on the Shared page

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

### Requirement: Saving files over WebDAV
Saving over a Files-area file through WebDAV SHALL replace its content in place. Files desktops
write for themselves (`._*`, `.DS_Store`, `Thumbs.db`, `desktop.ini`) SHALL NOT be stored.

#### Scenario: Save a file
- **WHEN** a member PUTs a file to `/dav/files/shared/Files/plan.txt`, then PUTs it again
- **THEN** the Files area holds one `plan.txt` with the new content, and the Trash is empty

### Requirement: Connect a computer
The Options menu of the Files page SHALL show how to mount Files on a computer: the WebDAV address,
the member's email, short instructions for Mac, Windows and Linux, and the member's app passwords,
which the member SHALL be able to create (shown once) and revoke.

#### Scenario: A new app password
- **WHEN** a member creates an app password named after their laptop
- **THEN** its secret is shown once, and the laptop is listed with the other app passwords

### Requirement: Add menu in Files
The Files page SHALL offer an Add menu to upload files, upload a folder and make a new folder, only
where the member may add. At the top, where the spaces are listed, new things SHALL go to the space new
items go to everywhere (Mine unless the member chose another), and it SHALL open with them selected.
When a single space is selected, Files SHALL open in it instead of listing it.

#### Scenario: A space a member only reads
- **WHEN** a member opens a folder of a space they only read
- **THEN** the page has no Add button

#### Scenario: Add from the top
- **WHEN** a member with Mine and Family selected makes a folder at the top of Files
- **THEN** it is made in Mine, which opens with the folder selected

#### Scenario: One space selected
- **WHEN** a member with only Family selected opens Files
- **THEN** the files of Family are listed, and Add puts new things there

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

### Requirement: Edit text files
Members who can edit a space SHALL edit its text files up to 1 MB in the app: Markdown beside its preview
(one at a time on a phone), code with its colors and line numbers, plain text, and CSV or TSV files as a
table or as text. Edit SHALL be in Quick Look and in the file's menu. A save SHALL keep the file's line ends,
byte order mark and CSV separator. Files that aren't UTF-8 text SHALL NOT be edited. Closing the editor with
unsaved changes SHALL ask first. Files of imported storage folders SHALL only be saved as a copy.

#### Scenario: Change a note
- **WHEN** a member opens a Markdown file, presses Edit, writes a line and saves
- **THEN** the file has the new content, under the same name and in the same folder

#### Scenario: A table
- **WHEN** a member changes a cell of a CSV file separated by semicolons, and saves
- **THEN** the other cells are unchanged, and the separator is still a semicolon

#### Scenario: Closing by mistake
- **WHEN** a member closes the editor with changes that aren't saved
- **THEN** the app asks whether to keep editing or to close without saving

#### Scenario: A member who only reads the space
- **WHEN** a member opens a file of a space they only read
- **THEN** the file is shown without Edit, and the server refuses a change

### Requirement: New text files
Where a member may add files, Files SHALL offer a new Markdown note and a new text file. Nothing SHALL be
stored before the first save.

#### Scenario: Write a note
- **WHEN** a member picks New Markdown note, names it "groceries", writes and saves
- **THEN** `groceries.md` is in the folder on screen

### Requirement: File versions
Each change of a file's content SHALL keep the content before it as a version. The original SHALL be kept as
long as the file, and the 20 latest versions for 90 days. Members who can edit the space SHALL see the
versions, what they held, when and by whom they were saved, and bring one back, which is a change like
another. Versions SHALL follow the file when it moves or comes back from the Trash, go with it when it is
deleted for good, and count in the storage used.

#### Scenario: Bring the original back
- **WHEN** a member opens the versions of a note changed three times and restores the original
- **THEN** the note has its first content again, and the last content is among its versions

#### Scenario: Save from a computer
- **WHEN** a text editor saves the same file over WebDAV every minute
- **THEN** these saves make one version, not one each

### Requirement: Changes at the same time
A save SHALL name the content it started from. When the file has changed since, the server SHALL refuse with
the code `changed`, and the app SHALL offer to save as a copy or to load the other version.

#### Scenario: Two editors
- **WHEN** two members edit the same list, and the second one saves after the first
- **THEN** the first one's save is kept, and the second one is offered to save a copy

### Requirement: Previews of pages
Markdown and HTML files SHALL be previewed as pages, without running scripts or loading anything from the
internet. HTML inside Markdown SHALL stay text.

#### Scenario: A page with a script
- **WHEN** a member opens an HTML file that holds a script and a picture of another site
- **THEN** its text is shown, the script doesn't run, and the picture isn't requested

### Requirement: Edit pictures
Members who can edit a space SHALL edit its JPEG, PNG, WebP and HEIC pictures in the app: crop, straighten,
turn, mirror, brightness, contrast and color, by touch, mouse or keyboard. The server SHALL apply the edit to
the full-size file and keep when and where it was taken. The edit SHALL be saved in place, with a version, or
as a copy in the same folder. An edited HEIC picture SHALL become a JPEG.

#### Scenario: Turn a scan
- **WHEN** a member opens a picture, turns it and saves
- **THEN** the file holds the turned picture, and the one before is among its versions

#### Scenario: A copy
- **WHEN** a member saves an edit of `plan.png` as a copy
- **THEN** `plan (copy).png` is beside it, and `plan.png` is unchanged

#### Scenario: Changed meanwhile
- **WHEN** a member saves an edit of a picture that someone else has just changed
- **THEN** nothing is overwritten, and the member may save a copy

### Requirement: Edit PDFs
Members who can edit a space SHALL edit its PDFs in the app. They SHALL put pages in order, turn and delete
them, add pages from PDFs and JPEG or PNG pictures, and save some pages as a new PDF. They SHALL fill in form
fields and put on a page a signature, text, a date, ticks, crosses, highlights and drawings, and move, resize,
remove and undo them before saving. All but free drawing SHALL work with the keyboard alone. A save SHALL keep
the version before it.

#### Scenario: Sign a contract
- **WHEN** a member opens a contract, fills in its fields, signs on the pad and saves
- **THEN** the file holds the filled fields and the signature, and the unsigned contract is among its versions

#### Scenario: Put a scan in order
- **WHEN** a member moves the last page first, turns it and saves
- **THEN** the file has that page first and turned

#### Scenario: Other alphabets
- **WHEN** a member writes a text in Cyrillic
- **THEN** the saved page shows it as typed

### Requirement: Deleted pages leave the file
When a member deletes pages of a PDF or saves some pages as a new one, the file SHALL hold nothing of the other
pages: no text, picture, field value or chapter.

#### Scenario: Share a payslip without its second page
- **WHEN** a member deletes the second page and saves
- **THEN** the text and the pictures of that page aren't in the file any more

### Requirement: Kept signatures
A member SHALL be able to keep up to 5 signatures and delete them. Nobody else SHALL see them, the household's
owner and its admins included. They SHALL be sealed in the database, left out of exports, and deleted when the
member leaves. The app SHALL say that they are drawings, not certified electronic signatures.

#### Scenario: Sign again
- **WHEN** a member who kept a signature signs another PDF
- **THEN** the signature is offered, on every device of that member

### Requirement: PDFs that must not change
A protected PDF SHALL be shown as read-only. When a PDF holds a certified signature, saving SHALL first say that
the change breaks it, and offer a copy.

#### Scenario: A certified contract
- **WHEN** a member writes on a PDF signed with a certificate and saves
- **THEN** the app offers to save a copy, which leaves the signed file as it is

### Requirement: Previews of PDFs
PDFs SHALL be previewed as their pages one under the other, as wide as the preview, without a toolbar or a list
of pages, wherever Homy previews a file. Their text SHALL be selectable, and the keyboard SHALL scroll them. A PDF
that Homy can't open SHALL be left to the browser's own viewer.

#### Scenario: A PDF of two pages
- **WHEN** a member opens a PDF of two pages
- **THEN** both pages are shown one under the other, with nothing else, and their words can be selected

### Requirement: Change a share link
A member SHALL be able to change how long their link works, its password and what it allows, without
changing its address.

#### Scenario: Another password
- **WHEN** a member changes the password of a link
- **THEN** its address is the same, and visitors who had the old password are asked for the new one

#### Scenario: A child opens a link further
- **WHEN** a child allows more on a link a guardian approved
- **THEN** the link waits for a guardian again

### Requirement: Password tries on a share link
The system SHALL limit how many wrong passwords can be given to a link in a few minutes.

#### Scenario: Too many wrong passwords
- **WHEN** ten wrong passwords were given to a link within five minutes
- **THEN** the next try is refused, and the visitor is asked to wait

### Requirement: Name a share link
A member SHALL be able to give their share link a name of at most 100 characters, when making it or
later, without changing its address. The system SHALL show the name in place of the item's wherever it
lists the link to members and to visitors who opened it, and SHALL NOT say it while the link asks for
its password. Names given while they were private SHALL stay unseen by visitors.

#### Scenario: Tell two links apart
- **WHEN** a member makes two links to an album, "Grandparents" and "Friends"
- **THEN** the share window and the Shared page list them under these names

#### Scenario: A visitor opens a named link
- **WHEN** a visitor opens the link "Plans for the builder" to a folder
- **THEN** they see that name at the top

#### Scenario: Take the name away
- **WHEN** a member empties the name of a link
- **THEN** the link is listed and opened under the name of its item, at the same address

### Requirement: Changes through a share link
A link to a file, a document or a folder MAY let visitors change its files. This SHALL be off unless
the member turns it on, SHALL never allow more than what the member who made the link may do, and
SHALL be checked on every request. A visitor SHALL be able to edit a file, and in a folder add, rename
and delete files. The earlier content SHALL be kept as a version, and a deleted file SHALL go to the
Trash.

#### Scenario: Edit a text
- **WHEN** a visitor of a link that allows changes edits a file and saves it
- **THEN** the household sees the new content, and the earlier one among its versions

#### Scenario: Changed meanwhile
- **WHEN** someone else saved the file since the visitor opened it
- **THEN** the visitor's save is refused, and they are told

#### Scenario: A link that only shows
- **WHEN** a link doesn't allow changes
- **THEN** visitors are offered none, and the server refuses them

#### Scenario: The member may no longer edit
- **WHEN** the member who made the link loses the right to edit the item
- **THEN** visitors only see it

### Requirement: Share files in Homy
Sharing a file or a folder of Files in Homy SHALL move it to the Files of the space of the people
picked, and SHALL keep both when the name is taken there.

#### Scenario: A file for one person
- **WHEN** a member shares a file of their own Files with Marc
- **THEN** it is in the Files of the space they share with him

### Requirement: Delete a link that is over
The member who made a link to files, documents or an album, or a household manager, SHALL be able to delete it for good once it
no longer works. A link that still works SHALL be stopped first.

#### Scenario: Still working
- **WHEN** a member asks to delete a link that works
- **THEN** the system refuses, and the link still works

#### Scenario: Stopped
- **WHEN** a member deletes a link they stopped
- **THEN** no list of links shows it any more

### Requirement: Where the info panel shows
A click on a file SHALL show the info panel until it is closed or nothing is selected. Details in
Options SHALL keep it open, then as the member left it. Where there is no room beside the list, a
click SHALL show it in a drawer; in Columns, it SHALL be the last column.

#### Scenario: On a phone
- **WHEN** a member taps a file on a phone
- **THEN** its information shows in a drawer, with a button that opens the file

### Requirement: Clicks in Files
A click or a tap SHALL open a folder and show the information of a file, in the panes, in search results
and in Recents, unless Select mode is on or Shift, Cmd or Ctrl is held. A double click or Enter SHALL
open the file at once, without showing its information first.

#### Scenario: One click
- **WHEN** a member clicks a folder, then a file in it
- **THEN** the folder opens, then the file's information is shown and the file isn't opened

#### Scenario: Two clicks
- **WHEN** a member double-clicks a file
- **THEN** it shows in Quick Look
