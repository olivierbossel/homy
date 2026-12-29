## ADDED Requirements

### Requirement: A page of everything a member shares
The app SHALL have a page, Shared, that lists what the member shares: their links of every kind, and
the items they added that others see in Homy. It SHALL open from the account menu, the command palette,
a shortcut and the Share window; the former address of the links in Settings SHALL lead to it. Every
kind of link and every kind of item that can be shared SHALL be on it, those added later too. Guests
SHALL only see what they share in Homy.

#### Scenario: Links of every kind
- **WHEN** a member has a link to a folder and a link to a calendar
- **THEN** both are in one list, the newest first, which can be filtered by kind and searched

#### Scenario: A guest
- **WHEN** a guest opens the page
- **THEN** it shows what they share in Homy and nothing about links

### Requirement: Manage links from the Shared page
Each link on the Shared page SHALL offer to copy it, change it, stop it, send it by email when Homy can,
show its QR code and go to what it opens. Links that are stopped, refused, expired or whose item is gone
SHALL be hidden until the member asks for them, and SHALL then offer to be deleted for good; an expired
link SHALL also offer to be changed, to work again. Managers SHALL be able to list everyone's links, and
to approve or refuse those of children.

#### Scenario: Change a link
- **WHEN** a member picks Change on a link
- **THEN** the Share window opens on that link's settings, and saving keeps its address

#### Scenario: Stop, then delete
- **WHEN** a member stops a link
- **THEN** it leaves the list, is under "Stopped and expired", and can be deleted there for good

### Requirement: Manage what is shared in Homy
The system SHALL list the items the member added that are in Family or a shared space, or that wait for
a guardian to go there, whatever spaces the member selected, with who sees each. It SHALL leave out the
items of apps that are off, a contact or an event that is there with its book or calendar, and what is
in a listed folder of Files. The member SHALL be able to open each item, change who sees it and make it theirs alone.

#### Scenario: Only me
- **WHEN** a member picks Only me on a list in Family
- **THEN** the others no longer see it, it leaves the page, and Undo shares it again

#### Scenario: Waiting for a guardian
- **WHEN** a child picks Only me on a document that waits for approval
- **THEN** the request is taken back, and no guardian is asked any more

#### Scenario: Added by someone else
- **WHEN** another member added an item to Family
- **THEN** it isn't on the page of the member who only sees it

#### Scenario: A calendar of the Family
- **WHEN** a member who doesn't manage the household made a calendar of the Family
- **THEN** the page lists it, without a way to change who sees it
