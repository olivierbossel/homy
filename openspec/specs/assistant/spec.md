# assistant Specification

## Purpose
Defines the assistant that answers and acts on a household's data through tools, in the app, in
the chats and over MCP, within what the member may see and change.

## Requirements

### Requirement: Assistant with household tools
Members SHALL be able to send messages to an assistant that answers using tools over their
household's data (overview, bills, subscriptions, budget, transactions, documents, calendar,
contacts, shopping). Tools SHALL only see and change the member's household. Each tool call and
its result SHALL be part of the stored conversation.

#### Scenario: Tool loop
- **WHEN** a member asks to add milk to the shopping list and the model calls `add_shopping_items`
- **THEN** the item is on the list, and the reply contains the tool call, its result and the final
  answer

#### Scenario: No AI configured
- **WHEN** a member sends a message and AI is not configured
- **THEN** the server answers 409 with a message explaining how to set AI up

### Requirement: Conversations
Members SHALL list, read and delete their own conversations. A conversation SHALL continue when
its id is sent with a new message.

#### Scenario: Private to the member
- **WHEN** another member of the household opens a member's conversation
- **THEN** the server answers 404

### Requirement: MCP endpoint
The server SHALL expose the same tools over the Model Context Protocol at `/mcp`, authenticated
with an API token or signed in as a member, and beside them those that only agents have: the operations of the API and the
logs. Tools that delete SHALL be left out for an agent that may not delete.

#### Scenario: List and call
- **WHEN** an MCP client initialises, lists the tools and calls `search_contacts`
- **THEN** it receives the tool list and the matching contacts as text content

#### Scenario: Unauthenticated
- **WHEN** a request to `/mcp` has no valid token
- **THEN** the server answers 401

### Requirement: Tools follow enabled apps
The assistant, the MCP endpoint and chat channels SHALL only offer and run the tools of the
household's enabled apps, and the overview SHALL only cover enabled apps.

#### Scenario: MCP with Invoices off
- **WHEN** Invoices is off and an agent calls MCP `tools/list`
- **THEN** no bill tools are listed, and calling `list_bills` returns an error

### Requirement: Read-only assistant
When the assistant may not change things for a member, the assistant, MCP and chat channels SHALL
leave out the tools that create or change data, and calling one SHALL fail. A child profile SHALL add
an instruction to answer simply and keep away from money matters.

#### Scenario: MCP for a read-only member
- **WHEN** a read-only member's agent calls MCP `tools/list`
- **THEN** `add_event` and `add_shopping_items` are not listed, and calling `add_event` returns an error

### Requirement: Links to what the assistant found
Tool results in a conversation SHALL carry links to the bills, events, documents, photos, contacts and
shopping lists they found or changed, at most six per result and each item once, and the app SHALL show
them as chips that open the item in its app.

#### Scenario: Chip opens the list the assistant changed
- **WHEN** the assistant adds items to the shopping list with a tool
- **THEN** the tool result has a link of kind `list` with that list's id
- **AND** the chip opens the Shopping app on that list

#### Scenario: Calendar occurrences link once
- **WHEN** the calendar tool returns three occurrences of the same weekly event and a bill due date
- **THEN** the result links the event once, with the first occurrence's date, and the bill once

#### Scenario: Errors have no links
- **WHEN** a tool fails or its result was cut
- **THEN** its result has no links

### Requirement: Photo search tool
With Photos on, the assistant SHALL have a read-only `search_photos` tool that searches like the
Photos search box (text, person, place, dates) and links the photos it finds. Called without input,
it SHALL list the named people and places it can search by.

#### Scenario: Photos of a person
- **WHEN** a member asks for photos of Léa and the assistant calls `search_photos` with the person
  Léa
- **THEN** the result lists Léa's photos and links to them

### Requirement: Reading documents
With Documents on, `search_documents` SHALL return each document's best passage and page. A
read-only `read_document` tool SHALL return a document's details and text, in parts, or one page of
it. A write tool `update_document` SHALL rename a document, replace its tags or move it to a folder
by name. Both tools SHALL only reach documents the member can see.

#### Scenario: Answering from a document
- **WHEN** a member asks what notice period their lease has
- **THEN** the assistant can search, read the lease's text and quote the passage with its page

### Requirement: Entries from documents through the assistant
With Documents on, a read-only tool `document_entries` SHALL return a document's suggested entries
and the entries made from it. A write tool `add_document_entry` SHALL add one suggested entry. Its
title, amount, date, time and location MAY be corrected first. For a receipt, it SHALL either
attach the receipt to its matching transaction or add a new expense on an account named by the
member. A write tool `dismiss_document_entry` SHALL dismiss a suggestion.

#### Scenario: A receipt sent by chat becomes an expense
- **WHEN** a member asks the assistant to add a receipt as an expense on the family's account
- **THEN** `add_document_entry` adds the expense on that account, linked to the receipt

### Requirement: Limits of the document entry tools
The assistant's document entry tools SHALL:
- only reach documents the member can see
- fail when the entry's app is off
- put a new expense only on an account the member can see

Their results SHALL link the bill or event made and the document.

#### Scenario: Someone else's private account
- **WHEN** the assistant names an account that is private to another member
- **THEN** `add_document_entry` fails and nothing is added

#### Scenario: Read-only member
- **WHEN** a read-only member's agent lists the MCP tools
- **THEN** `document_entries` is listed, and `add_document_entry` and `dismiss_document_entry` are not

### Requirement: Calendar tools
The calendar tools SHALL include `calendars` (the calendars an agent may use, with their access),
`calendar` (a range), `add_event`, `update_event` and `delete_event`. The write tools SHALL name a
calendar by name or id. `add_event` without one SHALL use the default calendar of the space it names
in `space`, else of the space the member's new items go to.

#### Scenario: Add to a named calendar
- **WHEN** the assistant calls `add_event` with `calendar: "Sport"` and Sport has write access
- **THEN** the event is created in Sport

#### Scenario: Add without naming a calendar
- **WHEN** a member with no preference asks for a new event and names no calendar and no space
- **THEN** the event is in their own default calendar and other adults don't see it

### Requirement: Contact tools
The contact tools SHALL include `address_books` (the books an agent may use, with their access),
`search_contacts`, `contact_details`, `add_contact` and `update_contact`. The write tools SHALL name
a book by name or id. `add_contact` without one SHALL use the default book of the space it
names in `space`, else of the space the member's new items go to.

#### Scenario: Add to a named book
- **WHEN** the assistant calls `add_contact` with `address_book: "Work"` and Work has write access
- **THEN** the contact is created in Work

#### Scenario: A contact for the family
- **WHEN** a member with no preference asks for a new contact, then for one with `space: "family"`
- **THEN** the first is in their own default book and the second in the Family default book

### Requirement: Assistant follows spaces
The assistant SHALL only see items in the member's visible spaces, whatever the channel (app, chat,
MCP). Tools that create items SHALL take an optional space, given as "me", "family" or a shared
space's name, and use the member's default space without it. `list_spaces` SHALL list the member's
spaces and `share_item` SHALL move an item to one of them under the same rules as the app.

#### Scenario: Asking for a hidden list
- **WHEN** the father asks the assistant what is on the gift list shared between his wife and daughter
- **THEN** the assistant does not find it

#### Scenario: Creating in a shared space
- **WHEN** the mother asks the assistant to add "scarf" to a new list in the space shared with her daughter
- **THEN** the list is created in that space

### Requirement: Mail tools
The assistant SHALL offer mail tools for the member's own connected mail accounts, within each
account's assistant access: `mail_search` and `mail_read` (read), `mail_draft` (draft) and
`mail_send` (send). Mail SHALL be read live from the account and not stored, except attachments
the member asks to save, which go to their inbox.

#### Scenario: Search the inbox
- **WHEN** a member with a `read` account asks "did the plumber write?"
- **THEN** the assistant searches that account's inbox and answers from the messages found

#### Scenario: Save an attachment
- **WHEN** the member asks to file the PDF of a message
- **THEN** `mail_read` with `save_attachments` puts it in the member's inbox

### Requirement: Limits of the mail tools
`mail_send` SHALL NOT deliver anything: it prepares a message that waits for the member's
confirmation. A read-only assistant SHALL get `mail_search` and `mail_read` at most. The MCP
endpoint SHALL list and allow the same mail tools.

#### Scenario: Send waits for the member
- **WHEN** the assistant calls `mail_send`
- **THEN** no mail is delivered and the message waits for the member's confirmation

#### Scenario: Read-only member
- **WHEN** a member's assistant is read-only and their account allows `send`
- **THEN** only `mail_search` and `mail_read` are offered

### Requirement: Speak to the assistant
A member who can use the assistant SHALL be able to record what they want to ask, when the household
has something that listens. The words SHALL come back in the message box, to check, correct and send;
nothing SHALL be sent before that. The member SHALL see that the microphone is on and for how long, and
SHALL be able to drop the recording. The microphone SHALL go off when they stop, drop it or close
the assistant. A recording SHALL NOT be longer than five minutes, and SHALL NOT be stored.

#### Scenario: Speak and send
- **WHEN** a member records a question and stops
- **THEN** its words are in the message box, and it is asked once they press Send

#### Scenario: No microphone access
- **WHEN** the browser refuses the microphone
- **THEN** the app says how to allow it

#### Scenario: Nothing listens
- **WHEN** voice is set to simple, or the assistant is turned off for the member
- **THEN** the assistant shows no microphone, and the server refuses recordings with 409

### Requirement: Translating documents through the assistant
The assistant SHALL have a tool that translates a document the member can see to a language, and gives
the translation when it is ready, in parts when it is long. While it is being made, the tool SHALL say
so and the assistant SHALL tell the member where to find it. The tool SHALL be absent when Documents is
off and for read-only access.

#### Scenario: Already translated
- **WHEN** a member asks what a German contract says and its French translation exists
- **THEN** the assistant can answer from that translation

#### Scenario: Not ready yet
- **WHEN** a member asks the assistant to translate a long document
- **THEN** the assistant says it is being translated and links the document
