# inbox Specification

## Purpose
Gives each member one place to drop files, from the app, a chat or an email, where Homy reads them
and files them in the right app or waits for a review.

## Requirements

### Requirement: Receive files into the inbox
Members and API tokens SHALL be able to send files to the inbox. Each file SHALL become an inbox
item in status `processing`, with a processing job queued for it.

#### Scenario: Agent sends a photo
- **WHEN** an API token uploads `facture.jpg` with source `agent`
- **THEN** an inbox item with source `agent` and status `processing` is created

### Requirement: Read and classify incoming files
Processing SHALL use the household's reader. When AI is configured, it SHALL extract a
classification, the issuer, the household members it is about, metadata, the text and any amounts
due. A Swiss QR-bill SHALL give exact payment data with or without AI. When AI is off and there is
no QR-bill, simple rules SHALL suggest what they find in the text, marked as read without AI, and the
item SHALL go to `review` whatever the household lets Homy file. When they can't tell what it is, it
SHALL go there without suggestions.

#### Scenario: AI off
- **WHEN** a photo without text is processed and AI is off
- **THEN** its status becomes `review` and it has no extraction

#### Scenario: A bill without AI
- **WHEN** AI is off and an electricity bill's text says `Total à payer CHF 1'243.15` and `Payable jusqu'au 02.01.2027`
- **THEN** the item waits in `review` as an invoice with that amount and due date, and says to check it

#### Scenario: Text read locally
- **WHEN** `document_text` uses a local OCR model and a photo with enough text arrives
- **THEN** only its text is sent to the AI to classify it

### Requirement: Filing follows enabled apps
The inbox SHALL file bills into Invoices when it is on, otherwise as a document when
Documents is on, otherwise keep the item for review with nowhere to file it.

#### Scenario: Scan a bill with Invoices off
- **WHEN** Invoices is off, Documents is on, and a bill photo is filed
- **THEN** it becomes a document and no bill is created

### Requirement: Personal inbox
Inbox items SHALL belong to the member who sent them. Filing an item as a document SHALL save it to
the space the member picks, else where the sender's new items go (their own space unless they chose
Family); filing it as a bill SHALL follow the same rule. An item with no known sender SHALL go to
Family.

#### Scenario: Filing to my space
- **WHEN** a member files an inbox item as a document to their own space
- **THEN** the document and its file are in their space and other adults cannot open them

#### Scenario: A bill filed by itself
- **WHEN** a member with no preference sends a bill and it is filed without a space
- **THEN** the bill and its document are in their own space

### Requirement: Photos from the inbox
The reader SHALL classify a personal photograph as kind `photo`. When Photos is on, a JPEG, PNG or
WebP read as a photo with at least the sender's chosen confidence SHALL be filed to Photos in the sender's
default space; review SHALL offer filing any such image to Photos in a chosen space. Other files
SHALL be refused as photos.

#### Scenario: A photo sent from Telegram
- **WHEN** a member sends a beach photo to the household bot and the reader's confidence is above their threshold
- **THEN** it is filed to Photos and the chat reply says it was saved to Homy's photos

### Requirement: Photos of paperwork are scanned
When the Documents app is on, an image item that is paperwork SHALL be turned into a scanned PDF
before it is filed, if the page's outline is found in it. An item is paperwork when the reader
classifies it as anything but a photo or, without AI, when enough text was read from it. The PDF
SHALL replace the photo, which is no longer kept. Photos and images without a page outline SHALL
stay as they were sent.

#### Scenario: A contract photographed in a chat
- **WHEN** a member sends a photo of a contract to the assistant on Telegram and the AI reads it as a contract
- **THEN** the item becomes `{name}.pdf`, a straightened scan of the page, and is filed as a PDF document

#### Scenario: A holiday photo
- **WHEN** the reader classifies an incoming image as a photo
- **THEN** the image stays as it was sent

### Requirement: Files from email
Attachments of messages picked up from a member's email address SHALL become inbox items with
source `email`, owned by that member, with a note naming the sender and subject, and SHALL be read
and filed like any other inbox item.

#### Scenario: A bill by email
- **WHEN** a monitored message with `facture.pdf` arrives
- **THEN** an inbox item `facture.pdf` with source `email` is processed in the member's inbox

### Requirement: Tags of an item to review
Before filing an item, members SHALL choose its tags as in a document: from the tags they already see, or new ones.

#### Scenario: A suggested tag and a known one
- **WHEN** a member adds a tag of another document to an item under review and files it
- **THEN** the document has the suggested tags and that one

### Requirement: Confidence of a document
Each document read SHALL have a confidence from 0 to 100, shown in the list and in its preview, as a
number in a color that goes from red (low) to green (high): the
reader's own, lowered by each part it didn't find (type, title, date, sender, tags), which the preview
SHALL name. Pointing at the score SHALL say why it is so, as the preview does in words. A bill without its amount or payee SHALL have at most 50, and a QR-bill at least 95.

#### Scenario: No date
- **WHEN** a contract is read with a confidence of 92% and no date is found
- **THEN** its confidence is 82, and the preview says that the date wasn't found

### Requirement: Accept, edit or reject
Members SHALL accept or reject a document from the list, its preview, its context menu and its edit
window. Editing SHALL keep the title, type, date, tags, folder, space, place and payment details for when it
is accepted. Accepted without a place, a bill whose amount and payee are known SHALL go to the bills to
pay, a photo or a picture that could not be read to Photos, anything else to Documents. Rejecting SHALL ask first, then delete the item and
its file for good.

#### Scenario: Accept from the list after an edit
- **WHEN** a member changes the title of a document, saves, then accepts it from the list
- **THEN** a document with the new title is in Documents, and the entry leaves the Inbox

#### Scenario: Reject
- **WHEN** a member rejects a document and confirms
- **THEN** the item and its file are deleted

### Requirement: One list of what waits
The Inbox SHALL list, the latest first, everything that waits for the member's answer, each with its own
answers: their documents, the invitations to events they haven't answered, and, only for who may answer and
while the app is on:
- documents, photos and links that a child they supervise asks to share (share, keep private);
- chores a child ticked (approve, reject);
- photos visitors sent to an album, one entry per album and visitor (accept, decline);
- what a document they just added could give another app, and payments of the same amount that came back at least three times and that no subscription follows
  (add, ignore).

An answer given in the app itself SHALL take the entry out of the Inbox, and the other way round. A click
SHALL open a preview beside the list, or in a drawer where there is no room. Members SHALL be able to show one
kind only. Refusing or ignoring SHALL ask first.

#### Scenario: An invitation
- **WHEN** a member is invited to an event and accepts it in the Inbox
- **THEN** the organizer sees their answer, and the invitation leaves the Inbox and the calendar's list

#### Scenario: A chore a child ticked
- **WHEN** a child ticks a chore with a reward and a parent approves it in the Inbox
- **THEN** the reward is paid and the chore waits nowhere

#### Scenario: Who isn't asked
- **WHEN** a child asks for a link to a calendar
- **THEN** it waits in their guardian's Inbox, and not in another member's

#### Scenario: Several photos from one visitor
- **WHEN** a visitor sends 12 photos to an album
- **THEN** who can edit the album has one entry, which accepts them all or, in its preview, one by one

#### Scenario: An ignored payment
- **WHEN** a member ignores a suggested subscription
- **THEN** that payee isn't suggested to them again, and other members still see it

#### Scenario: Documents already there
- **WHEN** a document added a month ago is read again
- **THEN** its suggestions stay with the document and don't come to the Inbox

### Requirement: What Homy accepted is told
Documents accepted by themselves SHALL stay listed in the Inbox for 7 days, apart from what waits, with a
way to open what they became.

#### Scenario: Accepted at night
- **WHEN** a document above the member's threshold arrives by email
- **THEN** the Inbox lists it under "Accepted by Homy" and nothing waits

### Requirement: Accepted from a chosen confidence
Every document SHALL wait for the member until they choose from which confidence (1 to 100) their documents
are accepted without them. From then on, a document of theirs with at least that confidence SHALL be
accepted by itself, bills included. A bill without its amount or payee, and what was read without AI,
SHALL always wait.

#### Scenario: Nothing chosen
- **WHEN** a contract with a confidence of 99 arrives and the member chose no threshold
- **THEN** it waits in their Inbox

#### Scenario: Above the threshold
- **WHEN** the member accepts from 90 and a contract with a confidence of 92 arrives
- **THEN** it is in Documents without waiting

#### Scenario: Another member's threshold
- **WHEN** the owner accepts from 50 and a document of another member, who chose nothing, arrives
- **THEN** it waits in that member's Inbox

### Requirement: Invitations by email
An invitation picked up from a member's address SHALL wait in their Inbox, and only theirs, while Calendar is on
and the event isn't over. The member SHALL be able to accept, answer maybe, or decline after a confirmation.
Accept and maybe SHALL add the event to the member's calendar; nothing SHALL be added before. A newer version SHALL
take the place of the one before, and SHALL ask again when the time or the place changed. An older version that
arrives late SHALL be left out. An event that a calendar of the member already has SHALL NOT wait here.

#### Scenario: Accepted
- **WHEN** the member accepts an invitation that came by email
- **THEN** the event is in their calendar and the entry leaves the Inbox

#### Scenario: Another time
- **WHEN** the organizer moves an event the member accepted
- **THEN** it waits again, and the event in the calendar moves once the member accepts

### Requirement: The organizer's cancellation
When the organizer cancels an invitation that waits, it SHALL leave the Inbox. When the event is in the member's
calendar, the Inbox SHALL ask whether to remove it or keep it.

#### Scenario: Cancelled after accepting
- **WHEN** a cancellation arrives for an event the member accepted
- **THEN** the event stays in the calendar until the member chooses to remove it

### Requirement: Telling the organizer
The answer SHALL be sent to the organizer from the invited address when the member has a connected account of that
address that can send mail. Otherwise, and when sending fails, the answer SHALL be kept and the member SHALL be told that
the organizer didn't get it. The member SHALL see which of the two applies before answering.

#### Scenario: An account that only reads
- **WHEN** a member answers an invitation received on an address without an outgoing server
- **THEN** Homy says that it can't tell the organizer

### Requirement: What others did is told
The Inbox SHALL tell a member that an item was shared with them (by "Share…", by a guardian's answer, or by a
move to another space in Files), that they were added to a space, and that a task was given to them, each
with who did it, until they open it or say "Got it". Only members who didn't see the item before SHALL be told, never guests. Items added
directly to a space SHALL NOT be told. Items of one kind that someone shares to the same space within ten
minutes SHALL be one entry. What the member can't see any more, and a task
that is done or no longer theirs, SHALL NOT be listed. A member SHALL be able to leave
the space from its entry, after a confirmation.

#### Scenario: A list shared with one person
- **WHEN** a member shares a shopping list with Ana
- **THEN** Ana's Inbox says who shared it, and nobody else's does

#### Scenario: Already seen
- **WHEN** an item that Ana sees in a shared space is then shared with the whole Family
- **THEN** the other members are told, and Ana isn't

#### Scenario: Taken back
- **WHEN** the item goes back to its owner before the member read about it
- **THEN** it isn't in the member's Inbox any more

#### Scenario: Added to a space
- **WHEN** a member is added to the space "Book club"
- **THEN** their Inbox says so, and they can open it, say "Got it" or leave

#### Scenario: A task given
- **WHEN** a member gives Ana a task of a shared list
- **THEN** Ana's Inbox says who gave it, until she opens it, says "Got it" or the task is done

### Requirement: Rewards in the Inbox
While Rewards is on, the Inbox SHALL list for parents what a child has done to win a reward (approve, reject), and SHALL
tell a member what they have won until they say "Got it". A chore SHALL be one entry only, its own.

#### Scenario: A task with a reward
- **WHEN** a child completes a task with a reward and a parent approves it in the Inbox
- **THEN** the child has won it, their Inbox says so, and it waits nowhere

#### Scenario: Another member
- **WHEN** something a child won waits for a parent
- **THEN** an adult who isn't a parent has no entry about it
