# app-shell Specification

## Purpose
Defines the Homy app experience shared by every module: connecting to a self-hosted server,
signing in, navigating, and managing household settings.

## Requirements

### Requirement: Server connection
An app that isn't served by its server SHALL guide a person step by step to it when none is configured: language, finding
the server, checking it, confirming its name and address, then signing in. It SHALL check the server through the health
endpoint before saving it. When the check fails it SHALL say which problem it is (no answer, not a Homy server,
certificate refused, plain `http` outside the home, too old) with what to do, and let the person try again. "Change
server" in Settings SHALL run the same steps, and sign the person out only once another server is confirmed.

#### Scenario: Unreachable server
- **WHEN** a person enters an address where nothing answers
- **THEN** the app says that nothing answers there, offers to try again, and does not save it

#### Scenario: Another program
- **WHEN** a web server that isn't Homy answers at the address
- **THEN** the app says that it isn't a Homy server

#### Scenario: A server with no account yet
- **WHEN** a person confirms a server where nobody has an account
- **THEN** the app opens the creation of the first account

#### Scenario: Plain http on the internet
- **WHEN** a person enters `http://` with an address outside their home network
- **THEN** the app refuses it and says that it needs `https`

### Requirement: Authentication screens
The app SHALL provide sign-in and account creation (with optional invite code), validate input
before sending it, show server errors in plain language, and keep people signed in across
restarts until they sign out or the session is rejected.

#### Scenario: Session rejected
- **WHEN** the server answers 401 to any request
- **THEN** the app clears the session and shows the sign-in screen

### Requirement: Navigation shell
Signed-in people SHALL see every module in a sidebar on wide screens and the most used
modules in a bottom dock on narrow screens, with the current module marked. The sidebar SHALL sit
directly on the page, without a background, border or shadow of its own, and SHALL mark the current
module with a soft neutral fill, quieter than the page's own actions. The current module SHALL stay
in view when the list is taller than the window. An "Ask Homy" bar and the command palette SHALL be
available on every screen.

#### Scenario: Keyboard palette
- **WHEN** a signed-in person presses ⌘K (Ctrl+K on Windows and Linux)
- **THEN** the command palette opens, ready to type in

#### Scenario: Quiet sidebar
- **WHEN** a member opens Photos on a wide screen
- **THEN** the sidebar has no frame, and Photos is marked with a soft fill and full-strength text

#### Scenario: Short window
- **WHEN** the window is too short for the whole list and a member opens the last module
- **THEN** the list scrolls so that module is fully visible

### Requirement: Today screen
The home screen SHALL greet the person, show the date, and present "To pay", "To review" and
"Today" sections. Each section explains what will appear there when it is empty.

#### Scenario: Empty household
- **WHEN** a new household opens Today
- **THEN** each section shows a short explanation instead of a blank area

### Requirement: Household settings
Settings SHALL be two pages. **Settings** holds only what affects the member: preferences, digest,
usage, their mailboxes, linking their own chats, their phones, their agent/API tokens, and each
app's personal preferences. **Household settings** holds what applies to everyone in the
household: name and currency, members and invitations, apps, chat channels, AI, categories,
storage, and each app's household settings.

#### Scenario: Two pages
- **WHEN** the owner opens Settings
- **THEN** it lists only their own sections, and Household settings has its own entry at the
  bottom of the menu

#### Scenario: A guest's settings
- **WHEN** a guest opens Settings
- **THEN** it has no Email section (guests can't connect mailboxes) and `/settings/email` sends
  them to Preferences; Household settings shows them General and Members, like a member

### Requirement: Settings sections
Each settings page SHALL say whom it affects, and each section SHALL have its own address.

#### Scenario: Old links
- **WHEN** someone opens `/settings?tab=email`
- **THEN** Settings → Email opens; `?tab=channels` opens Household settings → Channels for the owner
  and admins, and Settings → Messaging for others

#### Scenario: On a phone
- **WHEN** a member opens either settings page on a phone
- **THEN** the list of sections shows first, and a section opens on its own with a way back

### Requirement: Managing the household in settings
Owners and admins SHALL be able to edit the household name and currency, invite people with a
copyable single-use code, and remove members.

#### Scenario: Minimal household page for a member
- **WHEN** a member who is not owner or admin opens Household settings
- **THEN** they see General (the name and currency read-only, and Leave household), Members, and
  Categories when Money is on; any other section's address sends them to General

### Requirement: Tokens, language and theme
Every person SHALL be able to create, copy once, and revoke agent/API tokens, and choose language
(English, French) and theme (light, dark, system).

#### Scenario: Token shown once
- **WHEN** a person creates an API token
- **THEN** the secret is shown with a copy button and is not shown again in the token list

### Requirement: Household switching
People who belong to several households SHALL be able to switch the active household, and all
data SHALL reload for the chosen household. The switcher SHALL show only to them. The user menu SHALL offer
to create a household, for those the installation allows, and to join one with a code.

#### Scenario: Switch
- **WHEN** a person picks another household in the switcher
- **THEN** later requests carry that household and the screens refresh

#### Scenario: One household
- **WHEN** a person belongs to one household
- **THEN** there is no switcher, in the sidebar or the More sheet, and the user menu offers "New household…"

### Requirement: Shell follows enabled apps
The navigation, mobile dock, "More" sheet, command palette and Today SHALL only show enabled apps.
Household settings SHALL have an Apps section: editable for the owner, read-only for admins.

#### Scenario: Owner turns Budget off
- **WHEN** the owner turns Budget off in Household settings → Apps
- **THEN** Budget leaves the navigation, the palette and Today without reloading the app

### Requirement: Item context menus
Every item a member acts on SHALL open a menu of its actions by right click on desktop and by a
long press on touch screens, and the same actions SHALL stay reachable without it (the item's own
buttons, or a "…" button) for keyboard and screen-reader users. A long press SHALL NOT also open the
item. Actions a member may not take SHALL not be offered.

#### Scenario: Remove a shopping item by right click
- **WHEN** a member right-clicks a shopping item and picks Remove
- **THEN** the item leaves the list

#### Scenario: Long press on a phone
- **WHEN** a member holds a finger on a shopping item
- **THEN** its menu opens and the item does not open

#### Scenario: Keyboard path
- **WHEN** a member uses the item's "…" button
- **THEN** the same actions are offered

#### Scenario: Only allowed actions
- **WHEN** a member who is not owner or admin opens a photo's menu
- **THEN** Compress is not offered

### Requirement: Settings lists have context menus
Members, phones, storages and failed background jobs in Settings SHALL open a context menu with the
actions of their buttons, and a row with no action for the member SHALL open none.

#### Scenario: Remove a member from the menu
- **WHEN** the owner right-clicks another member and picks Remove
- **THEN** the member is removed, and right-clicking the owner's own row opens no menu

#### Scenario: Forget a phone and remove a storage
- **WHEN** the owner right-clicks a phone and picks Forget, or a storage and picks Remove
- **THEN** the same confirmation as the button asks first, then the phone is forgotten or the
  storage removed

#### Scenario: Act on a failed job
- **WHEN** the owner right-clicks a failed job
- **THEN** the menu offers Retry, Copy the error and Dismiss, and Dismiss clears the failure

### Requirement: Keyboard focus is always visible
Every control a member can reach with the keyboard SHALL show the same focus outline (2px solid
Ember, outside the element, following its corners) when it has keyboard focus, and SHALL NOT show
it after a mouse click or a tap. Menu items and options SHALL show focus with their highlight.
Controls that appear on hover SHALL also appear when focused.

#### Scenario: Tab shows the outline
- **WHEN** a member moves to a button with Tab
- **THEN** the button shows the Ember focus outline

#### Scenario: A click does not
- **WHEN** a member clicks a button that stays on the page
- **THEN** the button has focus but shows no outline

#### Scenario: Every page
- **WHEN** a member walks any module or settings page with Tab
- **THEN** every stop is visible on screen and shows the focus outline

### Requirement: Skip to content and focus after navigation
"Skip to content" SHALL be the first Tab stop of every signed-in screen and SHALL move focus to the
page. When a member opens another module from the navigation, the palette or a shortcut, focus
SHALL move to the new page; moves inside a module, redirects and the first load SHALL leave focus
where it is.

#### Scenario: Skip the sidebar
- **WHEN** a member presses Tab on a new screen, then Enter
- **THEN** focus is on the page, and the next Tab reaches its first control

### Requirement: Keyboard shortcuts
Pressing `g` then a module's letter SHALL open that module (`t` Today, `i` Inbox, `f` Files, `m`
Money, `d` Documents, `c` Calendar, `o` Contacts, `s` Shopping, `k` Todo, `p` Photos, `r` Chores),
`g j` Jobs, `g l` Shared, `g ,` Settings and `g h` Household settings. `?` SHALL list the shortcuts
of the apps that are on. Shortcuts SHALL NOT fire while the member types in a field or while a
dialog, menu or popover is open.

#### Scenario: Jump to the Inbox
- **WHEN** a member presses `g` then `i`
- **THEN** the Inbox opens with focus on the page

#### Scenario: Typing is not a shortcut
- **WHEN** a member types "gi" in a field
- **THEN** nothing but the field changes

#### Scenario: A page with shortcuts of its own
- **WHEN** a member presses `?` on Files
- **THEN** its own list is shown instead

### Requirement: Context menus from the keyboard
Shift+F10 or the Menu key SHALL open the context menu of the item that has focus, as a right click
does, with its first action focused.

#### Scenario: Shopping item actions
- **WHEN** a member focuses a shopping item and presses Shift+F10
- **THEN** the item's menu opens with its first action focused, and Esc closes it

### Requirement: Arrow keys in collections
In long collections (photos, documents, the Inbox, contacts, shopping items, bills, subscriptions)
the arrow keys SHALL move focus between items (↑/↓ to the row above or below, ←/→ between items of
a grid) and Home and End to the first and last item. Tab SHALL still move to the next control.

#### Scenario: Through a list
- **WHEN** a member focuses the first shopping item and presses ↓, then End, then Home
- **THEN** focus moves to the second item, then the last, then the first

### Requirement: My settings open beside the app
A link from an app to a section of the member's own settings SHALL open it in a drawer on the right,
without dimming or leaving the app, which SHALL show each change as it is saved. The address SHALL be
the section's own, and closing the drawer, or going back, SHALL return to the app as it was. From
the menu or by its address, a section SHALL open on the Settings page.

#### Scenario: Seeing what a setting does
- **WHEN** a member opens the gear in Documents and turns off the folder tree
- **THEN** the tree disappears behind the drawer, which stays open

#### Scenario: Back
- **WHEN** the drawer is open and the member goes back
- **THEN** it closes and the app is still there

#### Scenario: From a Calendar dialog
- **WHEN** a member follows "Connect an account" from the New calendar dialog
- **THEN** Connected accounts opens in the drawer, and closing it returns to the dialog

### Requirement: Pointer cursor on clickable elements
Everything a member can click SHALL show the pointer cursor: buttons, links, tabs, rows, menu items,
options, checkboxes, switches and their labels. Disabled controls SHALL NOT show it. Text fields
SHALL keep the text cursor, and handles to drag the grab cursor.

#### Scenario: Folder list in Documents
- **WHEN** a member moves the mouse over a folder in the list on the left of Documents
- **THEN** the cursor is a pointer

#### Scenario: Disabled button
- **WHEN** a button can't be used yet
- **THEN** the cursor over it is not a pointer

### Requirement: Comfortable controls
Every control SHALL be at least 40px in both directions with a mouse and 44px on touch screens,
counting its hit area; a control inside a chip or a field SHALL be at least 32px, and 40px on touch
screens. Links within a sentence follow the text. Normal text SHALL be 16px and hints 14px. This
applies to every page, menu, window, side sheet and settings page.

#### Scenario: On a phone
- **WHEN** a member opens any module, menu or window on a phone
- **THEN** every button, field and row is at least 44px high

### Requirement: Main action first
A page's header SHALL show its main action in words. Import, export, sync, settings and other rarer
actions SHALL be in one Options ("…") menu in the header, reachable with the mouse, touch and the
keyboard. No action SHALL be reachable only by right click, long press, double click or a shortcut.

#### Scenario: Contacts
- **WHEN** a member opens Contacts
- **THEN** New contact is a button, and Import, Export and Sync are in Options

### Requirement: Profile menu
The profile menu SHALL show the member's name and email, then Settings, Shared, the installation (for its
administrators) and, set apart, Sign out.

#### Scenario: Who is signed in
- **WHEN** a member opens the profile menu
- **THEN** their name and email are at the top and Sign out is last

### Requirement: The tools follow the member
On every app page and Inbox, once the page's header has scrolled out of view, a slim bar SHALL stay at the
top with a way back to the top, where the member is, the page's search if it has one, its main action and
its Options. The bar SHALL take one row, SHALL fit a 360px wide phone, and SHALL NOT move the content when
it appears. Each action SHALL exist once for the keyboard and screen readers, and the bar SHALL NOT cover
what has keyboard focus. The bar SHALL slide down into view and back up out of it; while it slides away it
SHALL be out of reach of the pointer, the keyboard and screen readers. With reduced motion it SHALL appear
and go at once.

#### Scenario: Add a contact from the middle of the list
- **WHEN** a member has scrolled down Contacts and presses the main action in the bar
- **THEN** a new contact opens, and the list is where they left it

#### Scenario: Search from the middle of a list
- **WHEN** a member opens search in the bar and types a word
- **THEN** the page shows the results from the top, and they go on typing in the page's own field

#### Scenario: Back to the top
- **WHEN** a member presses "Back to top" with the keyboard
- **THEN** the page is at its top, the bar is gone and focus is on the page's title

#### Scenario: Another section
- **WHEN** a member has scrolled down a section of Money and opens the section's name in the bar
- **THEN** they can go to any other section

#### Scenario: The header comes back
- **WHEN** a member scrolls back to the top of the page
- **THEN** the bar slides up out of the window, and only the header's own actions can be used

#### Scenario: Reduced motion
- **WHEN** a member whose device asks for reduced motion scrolls down and back up
- **THEN** the bar appears and goes without moving

### Requirement: Nothing jumps
Whatever appears, leaves, turns or changes place on a page SHALL move there, with one timing shared by the
whole app. What moves because of something else SHALL move in step with it. What is leaving SHALL be out of
reach of the pointer, the keyboard and screen readers. With reduced motion everything SHALL be in its place
at once.

#### Scenario: The folders make room for the bar
- **WHEN** a member scrolls down Documents on a computer and the slim bar slides in
- **THEN** the folders beside the documents slide down with it, and back up when it leaves

#### Scenario: Photos picked
- **WHEN** a member picks a first photo, then stops picking
- **THEN** the bar of what to do with them slides in, then out, and can't be used while it leaves

#### Scenario: Reduced motion
- **WHEN** the member's device asks for reduced motion
- **THEN** the folders and the bars are in their place without moving

### Requirement: Space selector in the shell
The sidebar, and the More sheet on a phone, SHALL show a space selector when the member sees more than one
space. Closed, it SHALL name the selected spaces, each with its icon except the member's own; when they don't fit it SHALL say how
many more there are, and its accessible name SHALL give them all. It SHALL open a menu with every space, the selected
ones checked, Mine first and Family second, "Select all" and "New space…". Picking a space SHALL switch to it: it
becomes the only one selected and the menu closes. With ⌘ or Ctrl held (click or Enter), or with a long press on a
touch screen, it SHALL be added to the selected spaces or taken out, and the menu SHALL stay open. The menu SHALL
explain both in one short text. The last selected space SHALL stay selected. A child SHALL see only their spaces.

#### Scenario: Switch to a space
- **WHEN** a member with Mine and Family selected clicks Family in the selector
- **THEN** the menu closes, the selector reads "Family" and every app shows only Family

#### Scenario: Unselect a space
- **WHEN** a member with Mine and Family selected clicks Family with ⌘ or Ctrl held
- **THEN** the menu stays open, the selector reads "Mine" and every app's lists leave Family out

#### Scenario: Add a space by touch
- **WHEN** a member with only Family selected presses and holds Mine on a phone
- **THEN** both are selected and the menu stays open

#### Scenario: On a phone
- **WHEN** a member opens the More sheet on a phone
- **THEN** the space selector is there, with the names of the selected spaces

### Requirement: Command palette
⌘K (Ctrl+K on Windows and Linux) SHALL open and close the command palette on every signed-in screen; on
a phone a search button in the header SHALL open it. Before the member types, it SHALL list what the page on screen
offers, the apps that are on, and what can be added. Typing SHALL find, whatever case and accents, those and also the
sections of apps, the settings pages the member has, their spaces and households, reporting a problem, the shortcuts and
signing out, by name, by place or by another word for them, the closest first. It SHALL NOT offer what the member can't
do, what an app that is off does, or a page action that deletes. Everything SHALL work with the keyboard alone, and what is picked SHALL run
once the palette has closed.

#### Scenario: A part of an app
- **WHEN** a member presses ⌘K, types "budg" and presses Enter
- **THEN** Money › Budget opens with focus on the page

#### Scenario: What the page does
- **WHEN** a member in Photos opens the palette, types "new album" and presses Enter
- **THEN** the palette closes and the new album window opens with its focus

#### Scenario: Add from anywhere
- **WHEN** a member in Contacts picks "New event" in the palette
- **THEN** the calendar opens with the new event form

#### Scenario: A plain member
- **WHEN** a member who is neither owner nor admin types "new chore" or "storage"
- **THEN** neither the new chore command nor the storage settings are offered

### Requirement: The palette learns
The palette SHALL move up the commands the member chooses often and lately, among those that match about as well. It
SHALL keep only the commands' ids, counts and dates, on the device, for each member and household, and never what was typed.

#### Scenario: A habit
- **WHEN** a member who picked "New contact" types "new" again
- **THEN** "New contact" is the first command

### Requirement: Ask Homy from the palette
The palette SHALL always offer to ask Homy what is typed: last, or first when the text ends with a question mark, when nothing
else matches, or when it was opened from the Ask bar.

#### Scenario: A question
- **WHEN** a member types "what is due this week?" in the palette and presses Enter
- **THEN** the assistant opens with that question

### Requirement: Finding items from the palette
Typing in the command palette SHALL also find what the member can see in the apps that are on and in Files, whatever case
and accents in names, in the selected spaces: at most five items for each app, in a fixed order, with a way to see the
others. Choosing one SHALL open it. An app that can't answer SHALL say so without holding back the others. Results that come late
SHALL NOT move the row the member chose. What is typed SHALL NOT be written to the logs.

#### Scenario: One search for everything
- **WHEN** a member types "zermatt" and has a contact, an event and a bill with that name
- **THEN** the palette lists each under its app, and Enter on the bill opens it

#### Scenario: Another member's items
- **WHEN** a member types the name of a contact that is private to someone else
- **THEN** it is not found

#### Scenario: An app that fails
- **WHEN** Contacts can't answer
- **THEN** the palette says so under Contacts and shows what the other apps found

### Requirement: Looking in one place
In the palette, `@` typed first SHALL look in Contacts only, `#` in Photos and `>` in the commands, and Tab on an app SHALL look in
that app only. The palette SHALL show where it looks, and Backspace in the empty field SHALL look everywhere again.

#### Scenario: Tab on an app
- **WHEN** a member types "money", presses Tab and types "zermatt"
- **THEN** only Money answers

### Requirement: Recent and favourite items
Before the member types, the palette SHALL list the items they opened lately and their favourite contacts and files, of the
apps that are on and the spaces selected. Recent items SHALL stay on the device, for each member and household, and be erased at
sign-out. One that is gone SHALL be said so and forgotten.

#### Scenario: Back to a bill
- **WHEN** a member opened a bill and opens the palette on another page
- **THEN** the bill is under "Opened lately"

#### Scenario: Sign-out
- **WHEN** the member signs out
- **THEN** the device keeps no recent item

### Requirement: Adding in one line
The palette SHALL offer to add what a line in English or French clearly asks: "add" or "buy" something to the member's
first shopping list, or a title with a day or a time as an event in their default calendar. It SHALL say what and when before
Enter, add it without leaving the page, and offer to undo it and to open it. It SHALL offer nothing when the line isn't clear or
the app is off.

#### Scenario: Shopping
- **WHEN** a member types "add oat milk" and presses Enter
- **THEN** oat milk is on their list, and Undo takes it off

#### Scenario: Event
- **WHEN** a member types "dentist tomorrow 14:30"
- **THEN** the palette shows the event with its date, from 14:30 to 15:30, and Enter adds it to their own calendar

### Requirement: Acting on what the palette finds
On an item it finds, the palette SHALL list what the member may do to it, by ⌘Enter (Ctrl+Enter), right click or long press: call, email
or copy a contact, mark a bill paid or open again, tick a shopping item or a chore, download or share a photo, a document or a file.
Escape SHALL go back to the results. Nothing listed SHALL delete.

#### Scenario: Pay a bill
- **WHEN** a member finds a bill, presses ⌘Enter and chooses "Mark paid"
- **THEN** the palette closes, the bill is paid and the member is told

#### Scenario: A chore of someone else
- **WHEN** a child finds a chore given to another member
- **THEN** the palette offers no way to tick it

### Requirement: Side panels stay in view
On a wide window, a panel beside the content of a page (the folders of Documents, the list of the Inbox, the
sections of the settings…) SHALL stay in view while the content scrolls, below the slim bar when there is one.
When it is taller than the window it SHALL scroll by itself. On a phone it SHALL stay part of the page.

#### Scenario: Reading a long document in the Inbox
- **WHEN** a member scrolls down an item of the Inbox on a computer
- **THEN** the list of items stays beside it, and another one is a click away

#### Scenario: Many settings in a small window
- **WHEN** the sections of the settings don't fit the height of the window
- **THEN** their panel scrolls, down to the last section, without moving the page

### Requirement: Items open over the content
What a member opens to read or edit SHALL open in a modal, in the middle of the window.
On a phone it SHALL be a sheet that floats at the bottom of the screen, above the on-screen keyboard. When its
content is longer than the window it SHALL scroll inside, with its title and its buttons in view. Drawers SHALL
only be used for what is read or used alongside the page.

#### Scenario: A contact on a computer
- **WHEN** a member opens a contact
- **THEN** it is in a modal in the middle of the window

#### Scenario: An event on a phone
- **WHEN** a member opens an event on a phone
- **THEN** it is in a sheet that stands off the bottom and both sides of the screen

#### Scenario: A long form
- **WHEN** a member scrolls to the end of a contact's form
- **THEN** the contact's name and Save are still in view

### Requirement: Drawers float
Every drawer SHALL float over the page or beside its content: with at least 12px of space between it and each
edge of the window, clear of the edges the device keeps for itself, and with round corners on all sides. It
SHALL fit the window, and scroll inside when its content is longer.

#### Scenario: My settings on a computer
- **WHEN** a member opens the settings of an app from it
- **THEN** their drawer is on the right, with the page visible above, below and to the right of it

#### Scenario: More on a phone
- **WHEN** a member opens More on a phone
- **THEN** its drawer stands off the bottom and both sides of the screen

### Requirement: Support Homy
The account menu SHALL offer "Support Homy", which opens the website's donate page in the browser. It SHALL NOT be offered to children or guests, nor in the iOS and Android apps.

#### Scenario: An adult
- **WHEN** an adult opens their account menu on a computer or in a browser and chooses "Support Homy"
- **THEN** the donate page opens in the browser

#### Scenario: A child or a guest
- **WHEN** a child or a guest opens their account menu
- **THEN** "Support Homy" isn't there

### Requirement: Ways to find the server
The installed apps SHALL list the Homy servers of the home network with their names, SHALL accept an address or a
pairing code, and on phones and tablets SHALL scan a QR code. They SHALL open `homy://connect` links holding an address, a
pairing code and an invitation code. A link SHALL never hold a session, and the app SHALL contact nothing before the
person confirms what the link names.

#### Scenario: On the home network
- **WHEN** a person opens the app at home, where a server named "Maison" runs
- **THEN** "Maison" is in the list, and choosing it checks and shows it for confirmation

#### Scenario: An invitation
- **WHEN** a person opens a link with an address and an invitation code, and confirms
- **THEN** the account form has the code filled in

#### Scenario: A hostile link
- **WHEN** a web page opens a `homy://connect` link
- **THEN** the app shows the address and does nothing until the person confirms

### Requirement: Pictures of people
Wherever a member picks a person, the app SHALL show the person's picture at the left of their name: the photo of the
contact card linked to them that the member sees, or else their initials.

#### Scenario: Assign a task
- **WHEN** a member opens the choice of who does a task, and Ana's contact card has a photo
- **THEN** Ana's photo is at the left of her name, and the others have their initials

#### Scenario: Invite with the keyboard
- **WHEN** a member types the start of a name in the guests of an event, then presses the down arrow and Enter
- **THEN** that member is invited

### Requirement: Destructive actions are red
Every action that takes something away (delete, remove, reject, decline, revoke, disconnect, leave, stop) SHALL be red
at rest, in buttons and in menus. Actions that only close or put off SHALL NOT be.

#### Scenario: The Inbox
- **WHEN** a member sees what waits in the Inbox
- **THEN** Reject is red, and Accept and Edit are not

### Requirement: Selecting several items
Wherever several items can be picked (Photos, Files, its Trash, the pages of a PDF), Cmd/Ctrl + click on an item SHALL
start selecting with it. While selecting, a click SHALL pick or drop an item, and Shift + click SHALL add every item
from the last one picked to this one, in the order shown, keeping those already picked.
Until another item is picked by itself, the next Shift + click SHALL move the end of that range: items past the new end
are no longer selected, and those picked before the range stay. Esc SHALL stop selecting.
On photos and pages, Enter and Space SHALL do the same with the same keys.

#### Scenario: A range
- **WHEN** a member Cmd-clicks the third photo, then Shift-clicks the eighth
- **THEN** the six photos from the third to the eighth are selected

#### Scenario: A shorter range
- **WHEN** a member picks the first item, Shift-clicks the twentieth, then Shift-clicks the tenth
- **THEN** the first ten items are selected, and the ten after them are not

#### Scenario: Photos never shown
- **WHEN** a member picks a photo, goes to a date years before and Shift-clicks a photo there
- **THEN** every photo between the two is selected, those that were never on the screen too

#### Scenario: Stop
- **WHEN** a member presses Esc while selecting
- **THEN** nothing is selected, and a click opens an item again
