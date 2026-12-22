## ADDED Requirements

### Requirement: Calendar feeds follow enabled apps
The calendar range and the private ICS feed SHALL include bill due dates only when Invoices is on,
subscription renewals only when Subscriptions is on, and birthdays only when Contacts is on.

#### Scenario: Invoices off
- **WHEN** Invoices is off and a member opens the calendar
- **THEN** no bill due dates are shown
