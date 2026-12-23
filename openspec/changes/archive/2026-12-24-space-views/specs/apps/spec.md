## ADDED Requirements

### Requirement: Apps declare how they show spaces
Each app SHALL declare how it shows several spaces: merged, scoped or none, for the whole app or
for each section. Calendar, Documents, Photos, Contacts and Shopping SHALL be merged and Chores
none. In Money, the overview and the budget SHALL be scoped; accounts, bills, recurring charges,
goals and companies merged; shared expenses and taxes none.

#### Scenario: Money sections
- **WHEN** a member opens Money → Accounts and then Money → Budget
- **THEN** Accounts lists every account they see, each marked with its space, and Budget shows
  one space with a space selector
