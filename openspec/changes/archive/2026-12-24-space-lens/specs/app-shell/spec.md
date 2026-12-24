## ADDED Requirements

### Requirement: Space lens in the shell
Under the household switcher (the sidebar, and the More sheet on a phone) the shell SHALL show the
space lens when the member sees more than one space: what it shows ("All spaces", one space's
name, or a count), opening a menu with a checkbox per space, the focus space, "Show all spaces"
and "New space…". The last shown space SHALL stay checked. A child SHALL see only their spaces.

#### Scenario: Hide a space
- **WHEN** a member unchecks "Parents" in the sidebar
- **THEN** the lens reads "2 spaces" and every app's lists leave "Parents" out

#### Scenario: On a phone
- **WHEN** a member opens the More sheet on a phone
- **THEN** the space lens is under the household switcher
