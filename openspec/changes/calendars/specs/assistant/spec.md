## ADDED Requirements

### Requirement: Calendar tools
The calendar tools SHALL include `calendars` (the calendars an agent may use, with their access),
`calendar` (a range), `add_event`, `update_event` and `delete_event`. The write tools SHALL name a
calendar by name or id, defaulting to the Family default calendar, or the member's own for a
private event.

#### Scenario: Add to a named calendar
- **WHEN** the assistant calls `add_event` with `calendar: "Sport"` and Sport has write access
- **THEN** the event is created in Sport
