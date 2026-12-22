## MODIFIED Requirements

### Requirement: Detect subscriptions from bills
The server SHALL suggest untracked recurring payees found in invoices and in outgoing transactions
that have regular intervals and stable amounts.

#### Scenario: Monthly bills
- **WHEN** Swisscom has bills of 8450, 8450 and 8990 one month apart, and no subscription matches
- **THEN** a suggestion for Swisscom, monthly, around 8450, is returned
- **AND** once a "Swisscom" subscription exists, the suggestion disappears

#### Scenario: Monthly card payments
- **WHEN** an account has outgoing "Netflix" transactions of −2290 one month apart
- **THEN** a monthly Netflix suggestion of 2290 is returned
