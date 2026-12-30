## ADDED Requirements

### Requirement: Allowed by the installation
External apps SHALL be off on a server until an installation admin allows them. While they are not allowed,
none SHALL be installed, listed, opened or called, and what was installed SHALL be kept.

#### Scenario: Not allowed
- **WHEN** external apps are not allowed on the server and an owner uploads a package
- **THEN** the server answers 403 and nothing is installed

### Requirement: Install a package
The household owner SHALL be able to install an app from a package file. Before anything is installed, they SHALL see
its name, id, version, digest, the permissions it asks for in plain words, and the descriptions of its assistant tools.
A package SHALL be refused with its reason when its manifest is missing or invalid, when it is over the limits (10 MB,
30 MB unpacked, 500 files), or when a file would leave its folder.

#### Scenario: Owner installs
- **WHEN** the owner picks a valid package and accepts what it asks for
- **THEN** the app is in the navigation of the household's adults

#### Scenario: Owner declines
- **WHEN** the owner closes the consent screen without accepting
- **THEN** nothing is installed

#### Scenario: Not the owner
- **WHEN** an admin or a member uploads a package
- **THEN** the server answers 403

#### Scenario: Hostile package
- **WHEN** a package holds a file named `../../etc/passwd`, or unpacks to more than 30 MB
- **THEN** the server answers 400 and keeps nothing of it

#### Scenario: Another household
- **WHEN** a household on the same server installs an app
- **THEN** the other households don't see it

### Requirement: Update a package
The owner SHALL be able to update an app with a package of the same id and a higher version. An update that asks for more
permissions SHALL ask for consent again, and until then the installed version SHALL stay. An update that removes or retypes a
field, or adds a required one to a collection, SHALL be refused.

#### Scenario: More permissions
- **WHEN** an update also asks for `contacts:read` and the owner declines
- **THEN** the installed version keeps working with what it had

#### Scenario: A field changes its type
- **WHEN** an update makes the text field `meter` a number
- **THEN** it is refused, with the name of the field, and the records are unchanged

#### Scenario: Older version
- **WHEN** the owner uploads version 1.1.0 over 1.2.0
- **THEN** the server answers 409

### Requirement: Who has an external app
An adult member SHALL have the household's external apps minus those the owner turned off for them. An app SHALL be off for a
child until the owner turns it on for them. Guests SHALL have none. An app a member doesn't have SHALL answer 404.

#### Scenario: Child
- **WHEN** the owner installs an app
- **THEN** a child doesn't see it, and sees it once the owner turns it on for them

#### Scenario: Guest
- **WHEN** a guest opens the address of an external app
- **THEN** the server answers 404

### Requirement: Sealed screens
The screens of an external app SHALL run in a frame with an origin of its own. An app SHALL NOT be able to read Homy's page,
session, cookies or storage, load anything from outside its package, send requests to the network, submit forms, open
windows, or take the member elsewhere. The same SHALL hold when a file of the app is opened by its address.

#### Scenario: Network
- **WHEN** an app calls `fetch` for an outside address or for Homy's API
- **THEN** the request is blocked

#### Scenario: Homy's page
- **WHEN** an app reads its parent's document, or its own cookies
- **THEN** the browser refuses

#### Scenario: Leaving the frame
- **WHEN** an app sets its own location to an outside address
- **THEN** the address isn't loaded, and the app loses its connection to Homy

#### Scenario: Opened by its address
- **WHEN** a signed-in member opens the address of an app's file in a tab
- **THEN** its scripts can't use the member's session

#### Scenario: Old address
- **WHEN** the address of a file is used after 12 hours, or after the app was removed
- **THEN** the server answers 404

### Requirement: Links to the outside
An app SHALL only open an outside address through Homy, which SHALL show the whole address and ask the member first. Only
`https`, `mailto` and `tel` addresses SHALL be accepted.

#### Scenario: Member declines
- **WHEN** an app asks to open an address and the member declines
- **THEN** nothing opens and the app is told

### Requirement: Tokens of an app
Calls of an external app SHALL use a token for one member, session, household and installed app, valid for 10 minutes and on
`/api/ext/v1` only. The app's code SHALL NOT receive it. It SHALL stop working when the app is turned off, updated or
removed, and when the member signs out.

#### Scenario: On another route
- **WHEN** an app's token is used on `/api/documents`
- **THEN** the server answers 401

#### Scenario: Turned off while open
- **WHEN** the owner turns an app off while a member has it open
- **THEN** its next call is refused and the page says that the app is turned off

### Requirement: Permissions
An external app SHALL reach the calendar, todo, contacts and shopping only with the permission for it, `read`, `write` or
`delete`, granted by the owner and allowed by the member who uses the app. It SHALL never see or change more than that member may.

#### Scenario: Granted
- **WHEN** an app with `todo:write`, allowed by the member, adds a task to the member's list
- **THEN** the task is on the list, added by that member

#### Scenario: Not granted
- **WHEN** an app with `todo:read` only adds a task
- **THEN** the server answers 403 and nothing is added

#### Scenario: Write is not delete
- **WHEN** an app with `calendar:write` deletes an event
- **THEN** the server answers 403

#### Scenario: Someone else's private item
- **WHEN** an app asks for an event in another adult's own space by its id
- **THEN** the server answers 404

#### Scenario: Read-only space
- **WHEN** a member with the read role in "Parents" uses an app that adds a contact there
- **THEN** the server answers 403

#### Scenario: Built-in app off
- **WHEN** Todo is off for the member and an app with `todo:read` lists tasks
- **THEN** the server answers 404

### Requirement: Each member allows their own data
An app SHALL NOT reach a member's calendar, todo, contacts or shopping before that member allowed it. The member SHALL be asked
the first time they open the app, SHALL be able to refuse and still open it, and to change their answer in Settings. For a child,
the owner SHALL answer. New permissions of an update SHALL be asked again.

#### Scenario: Owner can't answer for an adult
- **WHEN** the owner installs an app with `calendar:read` and another adult has not answered
- **THEN** calendar calls for that adult answer 403

#### Scenario: Refused
- **WHEN** a member refuses and uses the app
- **THEN** the app opens, its own records work, and it is told that the calendar isn't allowed

#### Scenario: Changed later
- **WHEN** a member takes back what they allowed
- **THEN** the app's next call for it answers 403

### Requirement: Records of an app
Each app SHALL have records of its own, in the collections of its manifest, checked against their fields. A record SHALL
belong to one space, the member's own unless they pick another, and follow the rules of spaces: who sees it, who changes it, and
the selected spaces. An app SHALL NOT reach the records of another.

#### Scenario: Private by default
- **WHEN** a member adds a record without naming a space
- **THEN** it is in their own space and another adult using the app doesn't see it

#### Scenario: Shared
- **WHEN** a member adds a record to Family
- **THEN** every member who has the app sees it

#### Scenario: Wrong field
- **WHEN** an app saves text in a number field, or a field that isn't in its manifest
- **THEN** the server answers 400 with the name of the field

#### Scenario: Two members change it
- **WHEN** a member saves a record that someone else changed since it was read
- **THEN** the server answers 409 and the other change is kept

#### Scenario: Another app's records
- **WHEN** an app asks for the id of a record of another app
- **THEN** the server answers 404

### Requirement: Limits of an app
A record SHALL be at most 64 KB and the records of an app at most 20 MB in a household. Over a limit, the server SHALL answer 409
with the usage and the limit. More than 600 calls a minute by a member's app SHALL answer 429.

#### Scenario: Storage full
- **WHEN** an app with 20 MB of records adds one
- **THEN** the server answers 409, existing records can still be read and deleted, and the owner sees the usage in the app's settings

### Requirement: Changes while open
An open app SHALL be told when records it can see, or data it may read, changed. The message SHALL name the kind of thing that
changed and nothing of its content. A closed app SHALL run nothing.

#### Scenario: Second member
- **WHEN** a member adds a shared record while another has the app open
- **THEN** the other's app is told that this collection changed, and can load it again

### Requirement: Turn off and remove
The owner SHALL be able to turn an external app off, which keeps its records and permissions, or remove it, which deletes its files,
permissions and records. Removing SHALL first say how many records will be deleted and offer to export the owner's data.

#### Scenario: Off and on
- **WHEN** the owner turns an app off and on again
- **THEN** its records are as they were

#### Scenario: Remove
- **WHEN** the owner confirms removing an app
- **THEN** its records are deleted for every member, and what it added to Todo or Calendar stays

### Requirement: External apps are recognizable
Homy SHALL draw the header of an external app itself, with its name and a mark that says it wasn't made by Homy. Its page SHALL
work with the keyboard alone, `Escape` and Homy's shortcuts included, and SHALL follow the member's language, theme and
reduced motion.

#### Scenario: Keyboard
- **WHEN** a member tabs through the page of an external app
- **THEN** the focus enters the app, passes its controls and comes out again

#### Scenario: Pretending to be Homy
- **WHEN** an app draws a Homy sign-in form
- **THEN** the header above it still shows the app's name and the mark

### Requirement: Logs of external apps
Homy SHALL log installs, updates, removals and refusals with the app's id, version, codes and counts. Logs SHALL NOT hold a
record's content, a message of the app, or an error text it wrote.

#### Scenario: Refused call
- **WHEN** an app calls something it has no permission for
- **THEN** the log names the app, the permission and the code, and nothing of what was sent
