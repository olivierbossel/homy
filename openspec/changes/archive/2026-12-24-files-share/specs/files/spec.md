## ADDED Requirements

### Requirement: Share links
The system SHALL let a member make a link to a file, an album, a Documents folder or a Files folder
they see, that anyone holding it can open without an account. A link MAY expire, MAY ask for a
password, and MAY forbid downloads (files are then only shown). The member SHALL be able to copy
the link again and stop it; a household manager SHALL be able to see and stop every link. A link
SHALL show only its item and what is inside it, as its creator sees it now: it SHALL stop working
while the item is in the Trash, when its creator can no longer see it or leaves the household,
when it expires and when it is stopped. A link made by a member whose uploads need approval SHALL
work only once a guardian approves it.

#### Scenario: Open a shared folder
- **WHEN** a visitor opens a link to a folder
- **THEN** they browse its files and sub-folders, and nothing outside it

#### Scenario: A password first
- **WHEN** a visitor opens a link with a password and gives a wrong one
- **THEN** nothing is shown until they give the right one

#### Scenario: Stopped
- **WHEN** the member stops a link
- **THEN** opening it says the link doesn't work

#### Scenario: In the Trash
- **WHEN** the shared item goes to the Trash
- **THEN** the link stops working, and works again once the item is restored

#### Scenario: A child's link
- **WHEN** a child makes a link
- **THEN** it doesn't work until a guardian approves it in Shared links

#### Scenario: Downloads off
- **WHEN** a link forbids downloads
- **THEN** its files are shown but not downloaded, and its folders can't be downloaded as ZIP
