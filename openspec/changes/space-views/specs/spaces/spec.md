## ADDED Requirements

### Requirement: Named spaces
A member SHALL be able to create a shared space with a name and chosen members, each with the `edit`
or `read` role, before anything is in it. The creator SHALL always be in it with `edit`. It SHALL
have at least one other member, all of them in the household, and a name of 1 to 80 characters.
Several spaces MAY have the same members. Sharing an item with exactly a set of members SHALL keep
giving the oldest space of that set.

#### Scenario: Parents
- **WHEN** Mom creates "Parents" with Dad as a reader
- **THEN** both are in it, Mom can edit and Dad can only read, and Léa does not see it

#### Scenario: Same people, two spaces
- **WHEN** Mom also creates "Taxes" with Dad, then shares an item with Dad
- **THEN** "Taxes" is its own space, and the item goes to "Parents", the older one

#### Scenario: Alone
- **WHEN** a member creates a space with no one else
- **THEN** the request is rejected with 400

### Requirement: How apps show several spaces
Every app SHALL show what is in several spaces in one of three ways, per app or per section:
- **merged**: every item the member sees in one view, each marked with its space, with a filter by
  space when the items are in more than one;
- **scoped**: totals of one space at a time, chosen with a space selector that lists Family, Mine,
  each shared space and "New space…", and remembers the choice for every scoped view;
- **none**: data about people, with no space.

#### Scenario: Calendar is merged
- **WHEN** a member has Family events and events in "Parents"
- **THEN** the calendar shows both, and the filter can show only "Parents"

#### Scenario: Budget is scoped
- **WHEN** a member picks "Parents" in the budget
- **THEN** the budget, the Money overview and net worth show "Parents" until they pick another space
