## MODIFIED Requirements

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
