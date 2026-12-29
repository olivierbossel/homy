# documents Specification

## Purpose
Keeps a household's documents: adding or scanning them, reading their content, filing and tagging
them, finding them again, and turning them into entries of other apps.

## Requirements

### Requirement: Upload and store documents
Members SHALL upload a file with an optional title, folder and tags. Each document SHALL belong
to one household, and other households SHALL NOT be able to read it.

#### Scenario: Upload a PDF
- **WHEN** a member uploads `lease.pdf`
- **THEN** a document titled `lease` is created with status `pending`
- **AND** an index job is enqueued

#### Scenario: Other household
- **WHEN** a user of another household requests that document or its file
- **THEN** the response is 404

#### Scenario: Same file twice
- **WHEN** the same bytes are uploaded twice in one household
- **THEN** two documents exist and they share one stored blob

### Requirement: Index document content
The server SHALL read every document with the household's reader. It SHALL use the text layer of
PDFs and text files. For images and scanned PDFs, it SHALL read the text with the local OCR model
when the household chose one for `document_text`, otherwise with the chosen provider.

#### Scenario: PDF text
- **WHEN** a PDF with a text layer is indexed
- **THEN** its text is stored and the document becomes `indexed`

#### Scenario: A photo read on the server
- **WHEN** a member uploads a photo of an invoice, AI is off and `document_text` uses a local OCR model
- **THEN** the invoice's text is stored and a search for a word in it finds the document

### Requirement: Suggested document details
When AI is configured, the server SHALL suggest a title, tags (preferring tags the household
already uses), a date and a kind for fields the user left empty, and keep what it found on the
document. Without AI, simple rules SHALL suggest a date and a kind from the document's text when they
can tell its kind; the title and tags stay as they are.

#### Scenario: Fields left empty
- **WHEN** a member uploads a document with only a title and AI reads it
- **THEN** the title stays, and a date, a kind and tags are suggested

### Requirement: Document passages
A document's text SHALL be cut into passages of about 1,000 characters, by page for PDFs, and each
passage SHALL be embedded when embeddings are available. When the model that searches documents
changes, the passages SHALL be embedded again with it in the background; until then those documents
SHALL be found by their words.

#### Scenario: Documents read before passages
- **WHEN** the server starts with documents that have no passages
- **THEN** their passages are built from the text already read, with no AI call

#### Scenario: Another model
- **WHEN** an admin has another model search documents, or the default one finishes downloading
- **THEN** the documents already there are embedded with it, without being read again

### Requirement: Organise documents
Members SHALL edit a document's title, kind, date, notes, tags and folder. They SHALL manage a
folder tree, shown next to the list (in a sheet on phones), and move a document into a folder from
its menu or by dragging it onto the folder. Deleting a folder SHALL keep its documents by moving
them to the parent. Each document and folder SHALL open a context menu with its actions (right
click, or long press on touch screens). The same actions SHALL stay reachable without it.

#### Scenario: Delete a folder
- **WHEN** a folder that contains documents is deleted
- **THEN** its documents move to the parent folder

#### Scenario: Delete a document
- **WHEN** the last document that uses a blob is deleted
- **THEN** the blob is removed from storage

#### Scenario: Drag onto a folder
- **WHEN** a member drags a document onto a folder of the tree
- **THEN** the document moves into that folder

### Requirement: Find documents
The document list SHALL filter by folder, tags and kind. With several tags, only documents that have all of
them SHALL be listed. With a query, it SHALL rank by full-text and title similarity, merged with the passages'
vector similarity when embeddings are available. With a model on this server, only documents close enough to
the search SHALL be found by meaning. Each result SHALL carry the passage that matched best and its page, when
the file has pages.

#### Scenario: Text search
- **WHEN** a member searches `bail`
- **THEN** documents whose title or content contains `bail` are returned first

#### Scenario: The passage that matched
- **WHEN** a member searches a word that only appears at the end of a long document
- **THEN** the result shows the passage with that word

#### Scenario: Another language
- **WHEN** a member searches `car` and a document only says `Skoda, première mise en circulation`
- **THEN** it is found

#### Scenario: About nothing here
- **WHEN** no document has the word searched, nor is about it
- **THEN** the search finds nothing

#### Scenario: Two tags
- **WHEN** a member filters by `health` and `2026`
- **THEN** only documents with both tags are listed

### Requirement: Download and preview
Members who can see a document SHALL download its file with its type and name, also when they only read its
space. The server SHALL send it inline by default, so the app can preview it, and files that could run in a
browser (HTML, SVG, XML) SHALL be sent so that they can't.

#### Scenario: Download
- **WHEN** a member requests the file of a document
- **THEN** its bytes are returned with the stored MIME type

#### Scenario: A member who only reads
- **WHEN** a member with the read role in a space opens one of its documents
- **THEN** its file is shown

### Requirement: Documents by space
Uploads and new folders SHALL take a space; a subfolder SHALL follow its parent. Search, tags,
folders and the contact activity SHALL include only documents the member can see.

#### Scenario: Search stays private
- **WHEN** an adult searches for words that only appear in another adult's private document
- **THEN** the document is not in the results

### Requirement: Manage tags
Members SHALL rename a tag on every document they can see. Renaming a tag to the name of another
tag SHALL merge them, keeping each document's other tags. Members SHALL also remove a tag from
every document they can see, and the documents SHALL stay.

#### Scenario: Merge two tags
- **WHEN** a member renames `impots` to `impôts`, which another document already has
- **THEN** every document has `impôts` once and `impots` is gone

### Requirement: Scan documents
Members SHALL scan paper documents from Documents: each photo added to a scan becomes a page. The
server SHALL look for the page's outline in each photo and use the whole photo when none is found.
Members SHALL be able to move a page's four corners, turn it by quarter turns, choose its colour
mode (auto, colour, greyscale, black & white, original), reorder and remove pages.

#### Scenario: No outline
- **WHEN** a photo has no page outline
- **THEN** the whole photo is the page and the member is told so

#### Scenario: Corners must outline a page
- **WHEN** a member sends corners that cross or leave the photo
- **THEN** the change is refused

### Requirement: Saving a scan
Saving a scan SHALL make one PDF document of its pages, in order. Each page SHALL be straightened
along its corners with its true proportions, with even lighting and white paper. The document
SHALL then be read and indexed like an uploaded file.

#### Scenario: A photographed page is straightened
- **WHEN** a member adds a photo of an invoice lying at an angle on a table
- **THEN** the page's corners are found and the finished page shows only the invoice, upright, on white paper

#### Scenario: Several pages make one PDF
- **WHEN** a member adds two photos, turns the second page, moves it first and saves
- **THEN** one PDF document with two pages is created, the turned page first

#### Scenario: A scanned page is searchable
- **WHEN** a scanned PDF is saved and `document_text` uses local OCR
- **THEN** its text is read and a search for a word in it finds the document

### Requirement: Scans are private and temporary
A scan SHALL be visible only to the member who started it, until it is saved or thrown away. A scan
SHALL expire a day after its last change, and its photos SHALL then be deleted. With the Documents
app off, scanning SHALL answer 404.

#### Scenario: Another member
- **WHEN** another member of the household asks for a member's scan or its pages
- **THEN** the server answers 404

#### Scenario: An abandoned scan
- **WHEN** a scan hasn't changed for a day
- **THEN** it and its photos are deleted

#### Scenario: Closing with pages
- **WHEN** a member closes the scanner with pages taken
- **THEN** the app asks before throwing them away

### Requirement: Documents file themselves
Once a document is read, the server SHALL put it in a folder from its kind. With the Standard
preset, each kind has a folder template, for example `Finance/Taxes/{year}`, `Health/{person}` or
`Contracts/{issuer}`, named in the household's folder language (English or French).
A document whose kind was only guessed by rules SHALL wait for a member to file it.

#### Scenario: A tax letter
- **WHEN** a tax document dated 2026 is read with the Standard preset in English
- **THEN** it is in `Finance/Taxes/2026`, those folders are created once and reused, and the sheet says "Filed in Finance/Taxes/2026"

#### Scenario: A guessed kind
- **WHEN** AI is off and rules take a document for an invoice
- **THEN** it says it is an invoice, and it is in no folder

### Requirement: Values in folder templates
In a folder template:
- `{year}` SHALL come from the document's date (else when it was added).
- `{person}` SHALL come from the household member the document is about (else the member who added
  it).
- `{issuer}` SHALL come from who issued it.
- A segment whose value is unknown SHALL be left out.

#### Scenario: The person it is about
- **WHEN** the AI reads a medical document as being about the member Ana
- **THEN** it is filed in `Health/Ana`

### Requirement: Folders used for filing
When a document is filed, folders SHALL be looked up by name in the document's space and created
when missing, if the household allows it. A document of kind `other` SHALL go only to an existing
folder that the AI names.

#### Scenario: Private documents
- **WHEN** a member's private document is filed
- **THEN** it goes into folders of that member's own space, which others don't see

### Requirement: Filing respects a member's choice
The server SHALL NOT file a document whose folder a member chose (at upload, in the document, or
by moving it). The document SHALL show the folder it was filed in, and Undo SHALL take it out for
good. Members SHALL be able to file every document that has no folder by the current rules.

#### Scenario: Undo
- **WHEN** a member undoes the filing of a document
- **THEN** it has no folder, and filing it again later leaves it where it is

#### Scenario: A member's choice stays
- **WHEN** a document is uploaded into a folder
- **THEN** it stays in that folder after it is read

### Requirement: Automatic tags
When a document is read, the server SHALL add, in order:
1. the issuer, unless the household turned that off;
2. the year, if the household turned that on;
3. the AI's tags.

Tags SHALL be normalised and capped at the household's maximum (1–10, default 5). Tags already on
the document SHALL stay. Tags a member set SHALL NOT be changed. When the household prefers
existing tags, the AI SHALL get its most used tags to choose from.

#### Scenario: Issuer tag
- **WHEN** the AI reads a document issued by Assura and tags it `health`
- **THEN** its tags are `assura` and `health`

#### Scenario: Member tags
- **WHEN** a document is uploaded with tags
- **THEN** reading it leaves its tags as they were

### Requirement: Duplicate warning
When the household warns about duplicates, an upload of a file that is identical to a document
the member can see SHALL still succeed. The response SHALL name that document.

#### Scenario: Same file twice
- **WHEN** a member uploads a file that is already in Documents
- **THEN** the app says so and offers to open the other document

### Requirement: Documents settings
The household SHALL have Documents settings that only the owner and admins change and every member
can read:
- filing preset (Standard, by year only, off)
- folder language
- creating missing folders
- a folder rule per kind: a path of up to 5 folders with `{year}`, `{person}` and `{issuer}`; an
  empty rule keeps the kind out of folders
- automatic tags (issuer, year, reuse existing tags, maximum)
- duplicate warning
- default scan colour

#### Scenario: A member can't change the household's settings
- **WHEN** a member who is not an admin changes the Documents settings
- **THEN** the server answers 403, and the app shows the settings read-only

#### Scenario: An invalid rule
- **WHEN** an admin saves a rule with an unknown placeholder or more than 5 folders
- **THEN** the change is refused

### Requirement: Documents preferences
Each member SHALL have their own Documents preferences:
- documents they send in a chat are filed when Homy is sure, or always wait in their Inbox
- their scan colour (else the household's)
- whether a scanned page's outline is looked for
- the list order without a search (document date, date added, title)
- whether the folder tree is shown

#### Scenario: Preferences are one member's
- **WHEN** a member sorts by title and hides the folder tree
- **THEN** other members' lists are unchanged

#### Scenario: Scanning without outline detection
- **WHEN** a member who turned page outline detection off adds a photo to a scan
- **THEN** the whole photo is the page, in the member's scan colour

### Requirement: Folder rule tokens
A folder rule's field SHALL list the tokens it accepts, each with what it stands for, when the
admin types `{` or uses the field's button. Typing on SHALL filter the list by token and label,
whatever the case and accents. Picking a token, by keyboard or pointer, SHALL write it at the
caret without saving the rule.

#### Scenario: Picking a token
- **WHEN** an admin types `Contrats/{`, then `ye`, and presses Enter
- **THEN** the list goes from every token to `{year}` only, the field holds `Contrats/{year}`, and
  the rule is saved once the admin leaves the field

#### Scenario: Closing the list
- **WHEN** an admin presses Escape while the tokens are listed
- **THEN** the list closes and the field keeps its text

### Requirement: Entries from documents
Once a document is read, it SHALL suggest the entries it could give in the apps that are on:
- an invoice with an amount: a bill (Money)
- a receipt with an amount: an expense on an account the member sees (Money)
- each regular payment a contract or policy sets, with an amount and interval: a subscription
  (Money), up to 5
- each appointment or deadline a document sets: an event (Calendar), up to 5

#### Scenario: A receipt meets its bank transaction
- **WHEN** a receipt of CHF 54.20 dated 2 December is read and the account has an unlinked transaction of −54.20 on 3 December
- **THEN** the expense suggestion names that transaction, and adding it attaches the receipt to it instead of creating another

#### Scenario: An appointment
- **WHEN** a letter sets an appointment on 12 January 2027 at 14:30 and a member in Zurich adds it
- **THEN** an event at 13:30 UTC is created in Calendar, linked to the letter

### Requirement: Adding or dismissing a suggested entry
Each suggested entry SHALL be pre-filled from the reading and editable. A member SHALL add it or
dismiss it. An added or dismissed suggestion SHALL NOT be suggested again for that document, and
the document's other suggestions SHALL stay. A bill or an expense SHALL NOT be suggested again
once one is linked. Dismissing a kind of entry without naming a suggestion SHALL dismiss every
suggestion of that kind.

#### Scenario: An invoice becomes a bill
- **WHEN** a member adds the bill an invoice suggests, with the amount changed
- **THEN** a bill with that amount is created in Money, linked to the document, and the suggestion is gone

#### Scenario: Two policies in one letter
- **WHEN** a letter covers a household contents policy and a liability policy, and a member adds the liability one
- **THEN** it becomes a subscription linked to the letter, and the household contents policy is still suggested

### Requirement: Entries linked to their document
An entry made from a document SHALL link to it. The document SHALL list its entries, and each can
be unlinked without deleting the entry. A member SHALL see the entries only of documents they can
see. Creating an entry in an app that is off SHALL answer 409.

#### Scenario: A transaction takes one receipt
- **WHEN** a member attaches a second receipt to a transaction that already has one
- **THEN** the server answers 409

#### Scenario: App off
- **WHEN** Money is off
- **THEN** contracts suggest no subscription and creating one from a document answers 409

### Requirement: Automatic entries
The household SHALL choose when documents make entries on their own:
- off
- exact (the default): bills from Swiss QR-bills
- confident: also anything read with confidence ≥ 0.9, and receipts that match a bank
  transaction

It SHALL also choose which kinds of entry are suggested at all. Only the owner and admins change
this. Appointments, and what rules read without AI, SHALL only be suggested. An automatic entry that fails SHALL stay a suggestion
and SHALL NOT fail the reading.

#### Scenario: A sure invoice
- **WHEN** the household chose "confident" and an invoice is read with confidence 0.95
- **THEN** its bill is created and linked without a member asking

#### Scenario: By default
- **WHEN** an invoice without a QR-bill is read with the default settings
- **THEN** its bill is only suggested

#### Scenario: Read by rules
- **WHEN** the household chose "confident", AI is off and rules find an invoice's amount and sender
- **THEN** its bill is only suggested

### Requirement: Source document of an entry
The server SHALL give the document an entry (bill, transaction, subscription, event) comes from,
to members who can see that document. The Calendar event sheet, and Money's transaction, recurring
charge and bill sheets, SHALL link to it, and the link SHALL open that document.

#### Scenario: From the calendar back to the letter
- **WHEN** a member opens an event made from a letter
- **THEN** the event sheet shows "Source document" with the letter's title, and opening it shows the letter

#### Scenario: From Money back to the receipt
- **WHEN** a member opens a transaction a receipt was attached to
- **THEN** the transaction sheet shows "Source document" with the receipt's title, and opening it shows the receipt

### Requirement: Searchable scans
When the local OCR reads a PDF that Homy scanned, the document's file SHALL be replaced by the
same pages with the text read on them laid invisibly over each page, so other PDF viewers can
search and select it. PDFs Homy didn't make, and files of imported storage folders, SHALL never be
changed.

#### Scenario: A scanned invoice downloaded
- **WHEN** a member scans an invoice with the local OCR on, and downloads it once it is read
- **THEN** searching the PDF in a viewer finds its amount

#### Scenario: A PDF from elsewhere
- **WHEN** a member uploads a PDF without text that another app made
- **THEN** Homy reads it, and the file stays exactly as uploaded

### Requirement: Text layers for stored scans
Scans Homy made that have no text layer SHALL get one in the background once the household reads
documents with the local OCR, including scans made before Homy marked its PDFs. Each PDF
document SHALL be checked once. Only the file SHALL change; PDFs Homy didn't make, and files of
imported storage folders, SHALL stay as they are.

#### Scenario: Turning the local OCR on
- **WHEN** a household that stored scans without the local OCR chooses it for reading documents
- **THEN** those scans get their text layer in the background, and a PDF from another app stays unchanged

### Requirement: Translate a document
A member SHALL be able to translate the text of a document they can see, from the document and from its
menu, to the language they use the app in or another one offered. The translation SHALL be kept beside
the original, which SHALL NOT change, and everyone who can see the document SHALL be able to read it.
Homy SHALL translate in the background, show how far it is, and show the parts already translated.
Asking for a language already translated SHALL return that translation. A member SHALL be able to have
it made again, and to delete it when they may change the document. A document longer than what Homy
translates SHALL say where the translation stops.

#### Scenario: A letter in German
- **WHEN** a member who uses the app in French opens a German letter and chooses Translate
- **THEN** its French translation shows next to the original text, and stays there the next time

#### Scenario: Someone else asks
- **WHEN** another member who can see the document asks for the same language
- **THEN** they get the translation already made, and nothing is sent to an AI

#### Scenario: Not theirs to see
- **WHEN** a member asks for the translation of a document in another member's own space
- **THEN** the answer is 404

#### Scenario: Nothing to translate
- **WHEN** a member translates a document in which Homy found no text
- **THEN** the request is refused, saying the document has no text

#### Scenario: Translation is off
- **WHEN** translation is off for the household
- **THEN** the document says it isn't set up, with a link to the setting for owners and admins, and
  translations made before can still be read

#### Scenario: The document is read again
- **WHEN** a document's text changes after it was translated
- **THEN** the translation says it is out of date and offers to make it again

#### Scenario: It fails
- **WHEN** the AI doesn't answer after several tries
- **THEN** the translation says it failed, keeps the parts it has, and can be tried again

### Requirement: The space of a new document or folder
A document or folder added without naming a space SHALL go to the space of the folder it is added to,
when the member may add there, else where their new items go. An event made from a document SHALL be in
the document's space.

#### Scenario: Upload to a Family folder
- **WHEN** a member uploads a file into a folder of the Family space without naming a space
- **THEN** the document is in the Family space

#### Scenario: Upload with no folder
- **WHEN** a member with no preference uploads a file without naming a folder or a space
- **THEN** the document is in their own space

### Requirement: Adding documents from a window
"Upload" SHALL open the same window as Photos, for any kind of file, and SHALL name the folder the files
also go into. The scanner SHALL let the member pick the space of the scan before saving it, starting from
where their new items go.

#### Scenario: Upload in a Family folder
- **WHEN** a member opens a Family folder, presses "Upload" and adds a file
- **THEN** the window starts on Family and names the folder, and the document is in that folder and space

#### Scenario: Scan for the family
- **WHEN** a member scans a page and picks Family before saving
- **THEN** the document is in the Family space

### Requirement: Edit documents
Text, Markdown, code and CSV documents SHALL be edited as in Files, from the document and its menu, by members
who can edit their space. A saved document SHALL be read again so that searches find its new text. Its versions
SHALL work as in Files. Documents SHALL also offer a new Markdown note and a new text file, in the folder on
screen. A scan edited in the app SHALL NOT be built again with its text layer.

#### Scenario: Search for what was added
- **WHEN** a member adds a word to a Markdown document and saves
- **THEN** searching for this word finds the document

### Requirement: Edit the picture of a document
Members who can edit a document SHALL edit its file when it is a picture, as in Files. Its text SHALL be read
again after an edit.

#### Scenario: Crop a receipt
- **WHEN** a member crops the photo of a receipt in Documents and saves
- **THEN** the document shows the cropped receipt, and the search uses its new text

### Requirement: Edit the PDF of a document
Members who can edit a document SHALL edit its PDF as in Files. Its text SHALL be read again after an edit, and
a signed or changed PDF SHALL NOT be made again from its scan.

#### Scenario: Sign a lease
- **WHEN** a member signs the PDF of a document and saves
- **THEN** the document keeps its title, folder and tags, and holds the signed PDF

### Requirement: Choose tags
A document's tags SHALL be edited in a field that shows each tag with a way to remove it, proposes the tags the
member already sees as they type, and makes a new one. The tags filter SHALL list every tag with a search, take
several, and be cleared in one click. The search and the filters SHALL be on one row, except on phones, where the
search is above the filters. All of it SHALL work with the keyboard.

#### Scenario: Reuse a tag
- **WHEN** a member types `impo` in a document's tags, and another document has the tag `impôts`
- **THEN** `impôts` is proposed, and choosing it adds it

#### Scenario: Clear the filter
- **WHEN** a member clicks the cross of the tags filter
- **THEN** all the documents of the folder are listed again

### Requirement: Document information
A click on a document of the list SHALL show its information (a small preview, type, date, folder, space, tags,
file, size, date added, notes) beside the list, or in a drawer where there is no room, with a button that opens
the document. A file that can't be previewed, or is over 20 MB, SHALL show its icon instead. A double click SHALL
open the document at once. With the keyboard, Space SHALL show the information and Enter SHALL open the document.

#### Scenario: One click
- **WHEN** a member clicks a document
- **THEN** its information is shown, and the document isn't opened

#### Scenario: Two clicks
- **WHEN** a member double-clicks a document
- **THEN** it opens in its window

#### Scenario: Open file
- **WHEN** a member clicks Open file in the information
- **THEN** the document opens in its window

### Requirement: Share documents by link
A member SHALL be able to share a document or a folder of Documents by link from its menu, with the
options of every share link: a name, an end, a password, downloads and changes by visitors. A
document that Homy reads where it is stored SHALL NOT be open to changes.

#### Scenario: Share a folder of documents
- **WHEN** a member shares the folder "Insurance" by link
- **THEN** a visitor browses its documents and sub-folders, and nothing else

#### Scenario: Share one document
- **WHEN** a member shares a document by link
- **THEN** a visitor sees that document only
