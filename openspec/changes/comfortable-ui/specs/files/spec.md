## ADDED Requirements

### Requirement: One click opens in Files
A click or a tap on a folder or a file SHALL open it, unless Select mode is on or Shift, Cmd or Ctrl
is held.

#### Scenario: One click opens
- **WHEN** a member clicks a folder, then a file in it
- **THEN** the folder opens, then the file shows in Quick Look

### Requirement: Add menu in Files
The Files page SHALL offer an Add menu to upload files, upload a folder and make a new folder, only
where the member may add.

#### Scenario: A space a member only reads
- **WHEN** a member opens a folder of a space they only read
- **THEN** the page has no Add button

## MODIFIED Requirements

### Requirement: Selection and keyboard
A member SHALL select items with Cmd/Ctrl-click, extend with Shift-click or Shift-arrows, draw a
rectangle in Icons, select all, or tick items in Select mode, on any screen. The keyboard SHALL move
between items, open them (Enter), go up (Backspace), show Quick Look (Space), and list its shortcuts
(`?`). Each item, the pane's background and each breadcrumb segment SHALL open a context menu, and
the same actions SHALL be in each pane's "…" menu.

#### Scenario: Range selection
- **WHEN** a member Cmd/Ctrl-clicks one photo and Shift-clicks another
- **THEN** both and the photos between them are selected, and the download button offers them as
  one ZIP

#### Scenario: Back up a folder
- **WHEN** a member presses Backspace in a month folder
- **THEN** the year folder opens with the month selected

### Requirement: Info panel
An info panel, closed until the member asks for it (Details in Options) and then kept as they left
it, SHALL describe the selection: for a file, its kind, type, size, dates, storage, encryption,
whether the member may change it, its path, and for a document its tags and date; for a folder, its
content and storages; for several items, their count and size; with nothing selected, the current
folder. It SHALL link a photo to Photos and a document to Documents when those apps are on.

#### Scenario: Read only
- **WHEN** a member selects a file in a shared space they only read
- **THEN** the info panel says Read only, and says the editors of the space may change it

### Requirement: File manager actions
The Files page SHALL offer cut, copy, paste, rename, compress, extract, move to Trash and new folder
in context menus (right click, long press) and in each pane's "…" menu, only where the member may do
them; keys Cmd/Ctrl-C, -X, -V, F2, Delete or Cmd-Backspace, Cmd/Ctrl-Shift-N and Cmd/Ctrl-Z; drag
and drop of items between panes and onto folders (Alt copies) and of files from the computer; a
toast with Undo after each change; and a Trash view.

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

### Requirement: Connect a computer
The Options menu of the Files page SHALL show how to mount Files on a computer: the WebDAV address,
the member's email, short instructions for Mac, Windows and Linux, and the member's app passwords,
which the member SHALL be able to create (shown once) and revoke.

#### Scenario: A new app password
- **WHEN** a member creates an app password named after their laptop
- **THEN** its secret is shown once, and the laptop is listed with the other app passwords
